// Clippy counts only what is under `#[cfg(test)]` as test code:
// without it, it refuses this test and the panics it uses.
#![cfg(test)]

// The tests of the join: the engine's own maker starts a real shell
// on a real PTY, the shell's wake says which pane has something,
// that pane draws the shell's prompt, what is typed in the window
// reaches the shell, and a shell that is told to leave takes its
// pane with it. Where no PTY opens they are skipped
// (`flux-testpty`).
//
// The shell is `/bin/sh` and never the person's own. The maker is
// handed a program and no environment, so the program it is handed
// is a script, in a folder made for the test, that sets a made-up
// home and a fixed prompt, takes out what names a file to read at
// the start, and becomes `/bin/sh`. The tests of a shell's marks
// start a real zsh the same way.
//
// Each test waits for news up to a deadline: none sleeps for a
// while and hopes.

use std::cell::{Cell, RefCell};
use std::error::Error as _;
use std::ffi::OsStr;
use std::fs;
use std::io::Write as _;
use std::os::unix::ffi::OsStrExt as _;
use std::os::unix::fs::{PermissionsExt as _, symlink};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant, SystemTime};

use flux_clipboard::{ClipboardError, Held};
use flux_color::Color;
use flux_complete::Look;
use flux_config::{Config, Footer};
use flux_drawlist::{CellText, DrawList, Item, Text};
use flux_engine::{
    BranchAsked, BranchRead, ChangesAsked, CompletionAsked, CompletionFound, DetailAsked,
    EngineBranches, EngineChanges, EngineClipboard, EngineCompletions, EngineHistory, EnginePaths,
    EngineShell, FaceNamed, Handed, MakeShell, MarkedShells, News, NoShell, PaneRules, PathsAsked,
    Router, ShellSessions, ShellStart, ShellToStart, StateStart, Wake, WindowShape,
};
use flux_history::{Entry, Wrote};
use flux_input::{Input, Key, KeyInput, Modifiers, NamedKey, Press, Wheel};
use flux_keys::{Action, Keymap};
use flux_lookup::{Found, HistoryFiles, HistoryWorker, LookupWorker, ShellsHistory, list};
use flux_math::{Padding, PixelSize, Point, Scale, Size};
use flux_mux::{PaneId, Tab};
use flux_paneframe::BranchTold;
use flux_shellsession::StartError;
use flux_testdir::Scratch;
use flux_testlog::{Line, logged_by, logged_here};
use flux_testpty::{
    BACKGROUND_SAID, BACKGROUND_SCRIPT, NO_PERL, WINDOW_SIZE_FILE, WINDOW_SIZE_SCRIPT, or_skip,
};
use flux_testscene::{
    HalfItsSize, KEYBOARD, TERMINAL_FONT, WithPixels, default_theme, named, typed,
};
use flux_theme::Theme;
use flux_views::TerminalStyle;

const PROMPT: &str = "flux-engine-pty>";
// What the test types, and what the shell then prints on a row of
// its own.
const COMMAND: &str = "echo typed-here";
const PRINTED: &str = "typed-here";
const SCRIPT: &str = "shell-for-the-test";
// More lines than any test here prints.
const LINES_KEPT: usize = 10_000;
// Far longer than a shell takes to print its prompt: only a prompt
// that never comes waits this long.
const DEADLINE: Duration = Duration::from_secs(20);
const WINDOW: WindowShape = WindowShape {
    size: Size::new(1000.0, 600.0),
    buttons_width: 78.0,
};

// The engine's own maker, with one thing more: where no PTY opens
// here the test is to be skipped, and only the maker sees the error
// that says so.
#[derive(Debug)]
struct OrSkip {
    sessions: ShellSessions,
    skipped: Rc<Cell<bool>>,
}

fn is_no_pty(error: &NoShell) -> bool {
    error
        .source()
        .and_then(|cause| cause.downcast_ref::<StartError>())
        .is_some_and(|cause| matches!(cause, StartError::Pty(flux_pty::StartError::NoPty(_))))
}

impl MakeShell for OrSkip {
    fn make(&mut self, start: ShellStart<'_>) -> Result<Box<dyn EngineShell>, NoShell> {
        or_skip(self.sessions.make(start), is_no_pty).unwrap_or_else(|| {
            self.skipped.set(true);
            Err(NoShell::new("no PTY opens here"))
        })
    }
}

// Most tests here have no branch to see.
#[derive(Debug)]
struct NobodyLooks;

impl EngineBranches for NobodyLooks {
    fn ask(&mut self, _: BranchAsked) {}
}

impl EngineChanges for NobodyLooks {
    fn ask(&mut self, _: ChangesAsked) {}
}

impl EngineCompletions for NobodyLooks {
    fn look_up(&mut self, _: CompletionAsked, _: Instant) {}
}

impl EnginePaths for NobodyLooks {
    fn look_at(&mut self, _: PathsAsked, _: Instant) {}

    fn look_closely(&mut self, _: DetailAsked, _: Instant) {}
}

// Nothing run here is kept.
#[derive(Debug)]
struct NobodyKeeps;

impl EngineHistory for NobodyKeeps {
    fn keep(&mut self, _: Entry) {}

    fn read_again(&mut self) {}
}

fn script(home: &Path) -> String {
    let home = home.to_str().expect("a folder whose name is text");
    assert!(!home.contains('\''), "{home} cannot be quoted");
    format!(
        "#!/bin/sh\n\
         HOME='{home}'; export HOME\n\
         PS1='{PROMPT} '; export PS1\n\
         HISTFILE=/dev/null; export HISTFILE\n\
         unset ENV BASH_ENV PROMPT_COMMAND\n\
         exec /bin/sh\n"
    )
}

fn handed() -> Handed<'static> {
    Handed {
        text: &HalfItsSize,
        pixels: &HalfItsSize,
        now: Instant::now(),
        date: SystemTime::now(),
        zoom: 1.0,
    }
}

fn start(
    home: &Path,
    theme: Theme,
    shells: Box<dyn MakeShell>,
    clipboard: Box<dyn EngineClipboard>,
) -> StateStart {
    StateStart {
        window: WINDOW,
        keymap: Keymap::defaults(),
        keyboard: KEYBOARD,
        home: Some(home.to_path_buf()),
        theme,
        theme_named: None,
        sidebar: Config::default().sidebar,
        padding: Padding::NONE,
        terminal: TerminalStyle::new(TERMINAL_FONT),
        face: FaceNamed::of(&Config::default()),
        scrollback_lines: LINES_KEPT,
        rules: PaneRules::of(&Config::default()),
        // None: the tests that read it (`with_the_strip`) turn it on.
        footer: Footer {
            show: false,
            muted: false,
        },
        keeps_tabs: true,
        settings_file: None,
        shells,
        clipboard,
        branches: Box::new(NobodyLooks),
        changes: Box::new(NobodyLooks),
        completions: Box::new(NobodyLooks),
        paths: Box::new(NobodyLooks),
        history: Box::new(NobodyKeeps),
    }
}

// Drawn by itself before a box's text, and by no shell of these tests.
const MARK: &str = "\u{276f}";

// What each pane on screen draws, a line a row, in the panes' order. A
// header stuck at a pane's top draws a line typed a second time, over the
// pane's rows and so after its headers: that one is left out, as it is no
// row of the pane's.
fn grids(list: &DrawList) -> Vec<Vec<String>> {
    let mut grids = Vec::new();
    let mut rows_of = None;
    let mut is_over_them = false;
    for (item, clip) in list.clipped() {
        let Item::CellGrid(grid) = item else {
            is_over_them = rows_of == Some(clip);
            continue;
        };
        if rows_of == Some(clip) && is_over_them {
            continue;
        }
        rows_of = Some(clip);
        is_over_them = false;
        let mut rows = Vec::new();
        for row in &grid.rows {
            let mut line = String::new();
            for cell in &row.cells {
                while line.chars().count() < usize::from(cell.column) {
                    line.push(' ');
                }
                match &cell.text {
                    CellText::Char(character) => line.push(*character),
                    CellText::Cluster(cluster) => line.push_str(cluster),
                }
            }
            rows.push(line);
        }
        if rows != [MARK] {
            grids.push(rows);
        }
    }
    grids
}

fn rows(list: &DrawList) -> Vec<String> {
    grids(list).into_iter().flatten().collect()
}

// Each wake is news of its pane, handed to the router as the engine
// hands it, until the router is as waited for. A wake that never
// came would leave this waiting to its deadline. The news it took.
// `handed` is what the engine hands with each call, the same screen
// at each: news heard with another screen's cell would tell the
// shell that cell.
fn until<D>(
    router: &mut Router,
    news: &Receiver<PaneId>,
    handed: Handed<'_>,
    waited_for: &str,
    done: D,
) -> Vec<PaneId>
where
    D: Fn(&Router) -> bool,
{
    let began = Instant::now();
    let mut told = Vec::new();
    loop {
        if done(router) {
            return told;
        }
        let left = DEADLINE.saturating_sub(began.elapsed());
        match news.recv_timeout(left) {
            Ok(pane) => {
                told.push(pane);
                let _changed = router.hear(News::Shell(pane), handed);
            }
            Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => {
                let drawn = grids(&router.draw_list(handed));
                panic!("{waited_for} never came; news of {told:?}; drawn: {drawn:#?}")
            }
        }
    }
}

// Until the panes draw what is waited for. The news it took, and
// the rows then drawn.
fn until_drawn<D>(
    router: &mut Router,
    news: &Receiver<PaneId>,
    handed: Handed<'_>,
    waited_for: &str,
    done: D,
) -> (Vec<PaneId>, Vec<String>)
where
    D: Fn(&[String]) -> bool,
{
    let told = until(router, news, handed, waited_for, |router| {
        done(&rows(&router.draw_list(handed)))
    });
    (told, rows(&router.draw_list(handed)))
}

fn until_the_prompt_is_drawn(
    router: &mut Router,
    news: &Receiver<PaneId>,
    handed: Handed<'_>,
) -> Vec<PaneId> {
    let (told, _drawn) = until_drawn(router, news, handed, "the prompt", |drawn| {
        drawn.first().is_some_and(|row| row == PROMPT)
    });
    told
}

// The reader holds its wake to its end, and it ends when the shell
// and all it started have closed the PTY: with the router dropped,
// nothing else holds one, so the news ending says the shell is gone.
fn until_the_shell_is_gone(news: &Receiver<PaneId>) {
    loop {
        match news.recv_timeout(DEADLINE) {
            Ok(_) => {}
            Err(RecvTimeoutError::Disconnected) => return,
            Err(RecvTimeoutError::Timeout) => panic!("the shell never ended"),
        }
    }
}

// A router whose one pane has a real shell, with the news of it, or
// none where no PTY opens here.
fn with_a_real_shell(home: &Path) -> Option<(Router, Receiver<PaneId>)> {
    with_a_real_shell_handed(home, handed())
}

// The same, made with what the engine hands on some other screen.
fn with_a_real_shell_handed(home: &Path, handed: Handed<'_>) -> Option<(Router, Receiver<PaneId>)> {
    with_a_real_shell_themed(home, handed, default_theme())
}

// The same, with the theme the state is handed.
fn with_a_real_shell_themed(
    home: &Path,
    handed: Handed<'_>,
    theme: Theme,
) -> Option<(Router, Receiver<PaneId>)> {
    with_a_real_shell_of(home, handed, theme, Box::new(Holding(Held::Nothing)))
}

// What stands in for the system's clipboard, which no test reads:
// it holds what the test put on it.
#[derive(Debug)]
struct Holding(Held);

impl EngineClipboard for Holding {
    fn read(&mut self) -> Result<Held, ClipboardError> {
        Ok(self.0.clone())
    }

    fn write(&mut self, _: String) -> Result<(), ClipboardError> {
        Ok(())
    }
}

// The same, with what stands in for the clipboard.
fn with_a_real_shell_of(
    home: &Path,
    handed: Handed<'_>,
    theme: Theme,
    clipboard: Box<dyn EngineClipboard>,
) -> Option<(Router, Receiver<PaneId>)> {
    let program = home.join(SCRIPT);
    fs::write(&program, script(home)).expect("the script is written");
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755))
        .expect("the script may be run");

    let (tell, news) = channel();
    let shell = ShellToStart {
        program,
        login: false,
    };
    let sessions = ShellSessions::new(shell, Some(home.to_path_buf()), None, move |pane| {
        let tell = tell.clone();
        Wake::new(move || {
            // A test that has ended hears no more wakes.
            let _gone = tell.send(pane);
        })
    });
    let router = router_of(sessions, |shells| {
        (start(home, theme, shells, clipboard), handed)
    })?;
    Some((router, news))
}

// None where no PTY opens here.
fn router_of<'a, S>(sessions: ShellSessions, state: S) -> Option<Router>
where
    S: FnOnce(Box<dyn MakeShell>) -> (StateStart, Handed<'a>),
{
    let skipped = Rc::new(Cell::new(false));
    let shells = Box::new(OrSkip {
        sessions,
        skipped: Rc::clone(&skipped),
    });
    let (start, handed) = state(shells);
    let router = Router::new(start, handed);
    (!skipped.get()).then_some(router)
}

#[test]
fn a_pane_draws_the_prompt_of_the_real_shell_the_engine_started_for_it() {
    let home = Scratch::for_this_test(&[]);
    let (ran, lines) = logged_by(|| {
        let (mut router, news) = with_a_real_shell(home.path())?;
        let pane = router.tabs().current_tab().map(Tab::focus);
        let mut told = until_the_prompt_is_drawn(&mut router, &news, handed());
        if told.is_empty() {
            // The start already took the first frame: the prompt can
            // be drawn before this wait hears a wake.
            told.push(news.recv_timeout(DEADLINE).expect("news of its pane"));
        }
        drop(router);
        until_the_shell_is_gone(&news);
        Some((pane, told))
    });
    let Some((pane, told)) = ran else {
        return;
    };

    let pane = pane.expect("a tab in front");
    assert!(!told.is_empty(), "the prompt came with news of its pane");
    assert!(
        told.iter().all(|of| *of == pane),
        "all the news is of the one pane, {pane:?}: {told:?}"
    );
    assert!(
        lines
            .iter()
            .any(|line| line.text.starts_with("a shell started: ")),
        "{lines:?}"
    );
    for line in &lines {
        assert!(!line.text.contains(PROMPT), "{line:?}");
    }
}

// The keys a person presses for `text`, as the window makes them:
// Space is a named key that types a character.
fn keys_for(text: &str) -> Vec<Input> {
    text.chars()
        .map(|character| {
            Input::Key(if character == ' ' {
                KeyInput {
                    logical: Key::Named(NamedKey::Space),
                    unmodified: Key::Named(NamedKey::Space),
                    text: Some(" ".to_owned()),
                    press: Press::Pressed,
                    repeat: false,
                }
            } else {
                typed(&character.to_string())
            })
        })
        .collect()
}

// Typed as inputs, through the router, the pane's content and the
// session's writer to the real shell, whose echo and whose answer
// come back as news and are drawn: the command line the shell
// echoes, what the command prints on a row of its own, and the next
// prompt.
#[test]
fn a_command_typed_in_the_window_is_run_by_the_real_shell_and_what_it_prints_is_drawn() {
    let home = Scratch::for_this_test(&[]);
    let (drawn, lines) = logged_by(|| {
        let (mut router, news) = with_a_real_shell(home.path())?;
        let _at_the_prompt = until_the_prompt_is_drawn(&mut router, &news, handed());
        for input in keys_for(COMMAND) {
            assert!(!router.input(input, handed()), "a key sent draws nothing");
        }
        assert!(!router.input(Input::Key(named(NamedKey::Enter)), handed()));
        let waited_for = "what the command prints";
        let (_news, drawn) = until_drawn(&mut router, &news, handed(), waited_for, |drawn| {
            drawn.len() >= 3 && drawn.get(2).is_some_and(|row| row == PROMPT)
        });
        drop(router);
        until_the_shell_is_gone(&news);
        Some(drawn)
    });
    let Some(drawn) = drawn else {
        return;
    };

    assert_eq!(
        drawn,
        [&format!("{PROMPT} {COMMAND}"), PRINTED, PROMPT],
        "the command line echoed, what it printed, and the prompt again"
    );
    for line in &lines {
        assert!(!line.text.contains(PRINTED), "{line:?}");
        assert!(!line.text.contains("echo"), "{line:?}");
    }
}

fn panes(router: &Router) -> Vec<PaneId> {
    router
        .tabs()
        .tabs()
        .iter()
        .flat_map(Tab::pane_ids)
        .collect()
}

fn type_a_line(router: &mut Router, line: &str) {
    for input in keys_for(line) {
        // Drawn at once in a zsh's box, and else once the shell echoes it.
        let _drawn = router.input(input, handed());
    }
    let _drawn = router.input(Input::Key(named(NamedKey::Enter)), handed());
}

// Two real shells side by side, the second in focus. `exit` is typed
// as keys and goes to it: the shell leaves, its PTY ends, its wake
// brings news of its pane, and the take that answers closes the
// pane. The first shell is told all of the room again, takes the
// focus, and runs what is typed next.
#[test]
fn exit_typed_to_one_of_two_real_shells_closes_its_pane_and_the_other_draws_on() {
    let home = Scratch::for_this_test(&[]);
    let Some((mut router, news)) = with_a_real_shell(home.path()) else {
        return;
    };
    let _at_the_prompt = until_the_prompt_is_drawn(&mut router, &news, handed());
    router.run(Action::SplitRight, handed());
    let open = panes(&router);
    assert_eq!(open.len(), 2, "a second shell started");
    assert_eq!(router.tabs().current_tab().map(Tab::focus), Some(open[1]));
    let its_prompt = "the second shell's prompt";
    let _both_at_the_prompt = until(&mut router, &news, handed(), its_prompt, |router| {
        let grids = grids(&router.draw_list(handed()));
        grids.len() == 2 && grids[1].last().is_some_and(|row| row == PROMPT)
    });

    type_a_line(&mut router, "exit");
    let told = until(
        &mut router,
        &news,
        handed(),
        "the pane's closing",
        |router| panes(router).len() == 1,
    );
    assert_eq!(
        panes(&router),
        [open[0]],
        "the shell that was told to leave"
    );
    assert_eq!(told.last(), Some(&open[1]), "at news of that shell");
    assert_eq!(router.tabs().current_tab().map(Tab::focus), Some(open[0]));
    assert!(!router.quitting());

    type_a_line(&mut router, COMMAND);
    let what_it_prints = "what the command prints";
    let (_news, drawn) = until_drawn(&mut router, &news, handed(), what_it_prints, |drawn| {
        drawn.iter().any(|row| row == PRINTED) && drawn.last().is_some_and(|row| row == PROMPT)
    });
    assert!(
        drawn.contains(&format!("{PROMPT} {COMMAND}")),
        "the pane left echoed the command: {drawn:#?}"
    );
    drop(router);
    until_the_shell_is_gone(&news);
}

// Two hundred lines, each with its number, as `/bin/sh` counts them.
const PRINT_200_LINES: &str = "i=1; while [ $i -le 200 ]; do echo row-$i; i=$((i+1)); done";

fn numbered_rows(from: u16, to: u16) -> Vec<String> {
    (from..=to).map(|number| format!("row-{number}")).collect()
}

// A real shell prints more lines than its pane has rows, and the
// window is then made taller: the pane of the 1000 by 600 window
// holds 35 rows, the last 34 lines and the prompt, and a part of the
// line before; one 160 points taller holds ten more. The screen has no rows to fill
// them with, as Flux lifted them: the pane draws the ten lines
// before, which had left the screen, above those it showed.
#[test]
fn lines_a_real_shell_printed_off_the_screen_are_drawn_once_the_window_is_taller() {
    let home = Scratch::for_this_test(&[]);
    let Some((mut router, news)) = with_a_real_shell(home.path()) else {
        return;
    };
    let _at_the_prompt = until_the_prompt_is_drawn(&mut router, &news, handed());
    type_a_line(&mut router, PRINT_200_LINES);
    let (_printing, at_first) =
        until_drawn(&mut router, &news, handed(), "the last line", |rows| {
            rows.iter().any(|row| row == "row-200") && rows.last().is_some_and(|row| row == PROMPT)
        });
    let mut full = numbered_rows(166, 200);
    full.push(PROMPT.to_owned());
    assert_eq!(
        at_first, full,
        "a full screen, under the part of a row left over"
    );

    let taller = Size::new(WINDOW.size.width, WINDOW.size.height + 160.0);
    router.resize(taller, handed());
    let (_resized, once_taller) =
        until_drawn(&mut router, &news, handed(), "the lines above", |rows| {
            rows.first().is_some_and(|row| row == "row-156")
                && rows.last().is_some_and(|row| row == PROMPT)
        });
    let mut with_ten_more = numbered_rows(156, 200);
    with_ten_more.push(PROMPT.to_owned());
    assert_eq!(once_taller, with_ten_more);
    drop(router);
    until_the_shell_is_gone(&news);
}

// The window's edge dragged by 4 points: as many rows, and a quarter
// of one more to lay them out in. What the pane shows moves down by
// that, and the shell's program is sent no signal that its window
// changed: a trap for it runs before the shell's next command.
#[test]
fn a_part_of_a_row_more_moves_what_a_real_shells_pane_shows_and_signals_nothing() {
    let home = Scratch::for_this_test(&[]);
    let Some((mut router, news)) = with_a_real_shell(home.path()) else {
        return;
    };
    let _at_the_prompt = until_the_prompt_is_drawn(&mut router, &news, handed());
    type_a_line(&mut router, "trap 'echo sig''nalled' WINCH");
    type_a_line(&mut router, PRINT_200_LINES);
    let full = |rows: &[String]| {
        rows.iter().any(|row| row == "row-200") && rows.last().is_some_and(|row| row == PROMPT)
    };
    let (_printing, _drawn) = until_drawn(&mut router, &news, handed(), "the lines", full);
    let top = |of: &Router| {
        let list = of.draw_list(handed());
        let tops: Vec<f32> = list.cell_grids().map(|grid| grid.origin.y).collect();
        tops
    };
    // The pane is 566 points tall from 34, and its 36 rows are 576.
    assert_eq!(top(&router), [24.0]);
    router.resize(Size::new(1000.0, 604.0), handed());
    assert_eq!(top(&router), [28.0]);
    type_a_line(&mut router, COMMAND);
    let (_ran, drawn) = until_drawn(&mut router, &news, handed(), "the command", |rows| {
        rows.iter().any(|row| row == PRINTED) && rows.last().is_some_and(|row| row == PROMPT)
    });
    let signalled = |rows: &[String]| rows.iter().any(|row| row.contains("signalled"));
    assert!(!signalled(&drawn), "{drawn:#?}");

    router.resize(Size::new(1000.0, 620.0), handed());
    type_a_line(&mut router, COMMAND);
    let (_told, _said) = until_drawn(&mut router, &news, handed(), "the signal", signalled);
    drop(router);
    until_the_shell_is_gone(&news);
}

// A real shell prints more lines than its pane has rows, and the
// wheel is turned up ten notches over the pane: the ten lines
// before those it showed are drawn above them, at once, as the
// view is moved on the thread that draws and its frame taken
// there. Turned down past where it was, the view is at rest
// again, on the last lines and the prompt.
#[test]
fn the_wheel_turned_up_over_a_real_shells_pane_draws_the_lines_that_had_left_its_screen() {
    let home = Scratch::for_this_test(&[]);
    let Some((mut router, news)) = with_a_real_shell(home.path()) else {
        return;
    };
    let _at_the_prompt = until_the_prompt_is_drawn(&mut router, &news, handed());
    type_a_line(&mut router, PRINT_200_LINES);
    let (_printing, at_first) =
        until_drawn(&mut router, &news, handed(), "the last line", |rows| {
            rows.iter().any(|row| row == "row-200") && rows.last().is_some_and(|row| row == PROMPT)
        });
    let mut at_rest = numbered_rows(166, 200);
    at_rest.push(PROMPT.to_owned());
    assert_eq!(at_first, at_rest);

    let _over_the_pane = router.input(Input::PointerMoved(Point::new(600.0, 300.0)), handed());
    let up = Input::Wheel(Wheel::Lines { x: 0.0, y: 10.0 });
    assert!(router.input(up, handed()), "the view moved");
    assert_eq!(
        rows(&router.draw_list(handed())),
        numbered_rows(156, 191),
        "ten rows further back"
    );
    let down = Input::Wheel(Wheel::Lines { x: 0.0, y: -25.0 });
    assert!(router.input(down, handed()));
    assert_eq!(rows(&router.draw_list(handed())), at_rest);
    drop(router);
    until_the_shell_is_gone(&news);
}

const ASK_THE_WINDOW_SIZE: &str = "ask";

// On a screen where the made-up cell is `cell` pixels.
fn on(cell: &WithPixels) -> Handed<'_> {
    Handed {
        text: &HalfItsSize,
        pixels: cell,
        now: Instant::now(),
        date: SystemTime::now(),
        zoom: 1.0,
    }
}

// What the system says the shell's terminal is, asked by a command
// typed in the window: "rows columns across down". The file is read
// once it is there, and removed for the next asking.
fn window_size_read_by_the_shell(router: &mut Router, home: &Path, handed: Handed<'_>) -> String {
    for input in keys_for(&format!(". ./{ASK_THE_WINDOW_SIZE}")) {
        let _nothing_drawn = router.input(input, handed);
    }
    let _nothing_drawn = router.input(Input::Key(named(NamedKey::Enter)), handed);
    let file = home.join(WINDOW_SIZE_FILE);
    let began = Instant::now();
    let size = loop {
        if let Ok(size) = fs::read_to_string(&file) {
            break size;
        }
        assert!(
            began.elapsed() < DEADLINE,
            "the shell never wrote its window's size"
        );
        std::thread::sleep(Duration::from_millis(10));
    };
    assert_ne!(
        size, NO_PERL,
        "this test reads a PTY's size in pixels with perl, and there is none here"
    );
    fs::remove_file(&file).expect("the file just read");
    size
}

// The whole way, with nothing made up but the screen: the pixels
// the router is handed, as the engine hands on its renderer's, are
// the pixels a real shell's program reads from the system. The main
// area of the window holds 96 columns and 35 rows of the made-up
// cell, and the screen's pixels are those times one cell's: across
// by its width and down by its height, each as it was handed in. A
// new scale with the same cells reaches the program too.
#[test]
fn a_real_shells_program_reads_the_cell_s_pixels_the_router_was_handed() {
    let home = Scratch::for_this_test(&[(ASK_THE_WINDOW_SIZE, WINDOW_SIZE_SCRIPT)]);
    let plain = WithPixels(PixelSize {
        width: 13,
        height: 25,
    });
    let retina = WithPixels(PixelSize {
        width: 17,
        height: 34,
    });
    let Some((mut router, news)) = with_a_real_shell_handed(home.path(), on(&plain)) else {
        return;
    };
    let _at_the_prompt = until_the_prompt_is_drawn(&mut router, &news, on(&plain));
    assert_eq!(
        window_size_read_by_the_shell(&mut router, home.path(), on(&plain)),
        "35 96 1248 875\n",
        "96 by 13, 35 by 25"
    );
    // bash reads its terminal's size and writes it back as it begins each
    // prompt (readline, and `/bin/sh` is bash on a Mac): a size told in
    // between is undone by the old one. Its prompt comes after that.
    let _at_the_next = until_drawn(&mut router, &news, on(&plain), "the next prompt", |drawn| {
        drawn.len() > 1 && drawn.last().is_some_and(|row| row == PROMPT)
    });
    assert!(router.input(Input::Scale(Scale(2.0)), on(&retina)));
    assert_eq!(
        window_size_read_by_the_shell(&mut router, home.path(), on(&retina)),
        "35 96 1632 1190\n",
        "the same cells on another screen"
    );
    drop(router);
    until_the_shell_is_gone(&news);
}

const ASK_THE_BACKGROUND: &str = "ask-the-background";

// The whole way, with nothing made up but the color: the theme the
// state is handed, the pane's start, the engine's own maker, the
// session and its terminal, and back down the PTY to a real shell's
// program, which prints what it read. No theme has this background,
// so the answer can only be of the theme handed in.
#[test]
fn a_real_shells_program_reads_the_background_of_the_theme_the_state_was_handed() {
    let home = Scratch::for_this_test(&[(ASK_THE_BACKGROUND, BACKGROUND_SCRIPT)]);
    let theme = Theme {
        background: Color::from_rgb(0xab, 0xcd, 0xef),
        ..default_theme()
    };
    let Some((mut router, news)) = with_a_real_shell_themed(home.path(), handed(), theme) else {
        return;
    };
    let _at_the_prompt = until_the_prompt_is_drawn(&mut router, &news, handed());
    type_a_line(&mut router, &format!(". ./{ASK_THE_BACKGROUND}"));
    let answer = format!("{BACKGROUND_SAID}abab/cdcd/efef");
    let (_news, drawn) = until_drawn(&mut router, &news, handed(), "the answer", |drawn| {
        drawn.contains(&answer) && drawn.last().is_some_and(|row| row == PROMPT)
    });
    assert_eq!(
        drawn.iter().filter(|row| row.contains("rgb:")).count(),
        1,
        "one answer: {drawn:#?}"
    );
    drop(router);
    until_the_shell_is_gone(&news);
}

// What the stand-in clipboard holds, pasted by its action: through
// the router, the pane's content and the session's writer to the
// real shell, which has the bytes as typed. A plain `/bin/sh` asks
// for no marks round a paste, so the line is on its command line as
// it was copied; Enter then runs it, and what it prints is drawn.
#[test]
fn a_command_pasted_from_the_clipboard_and_entered_is_run_by_the_real_shell() {
    let home = Scratch::for_this_test(&[]);
    let (drawn, lines) = logged_by(|| {
        let board = Box::new(Holding(Held::Text(COMMAND.to_owned())));
        let (mut router, news) =
            with_a_real_shell_of(home.path(), handed(), default_theme(), board)?;
        let _at_the_prompt = until_the_prompt_is_drawn(&mut router, &news, handed());
        router.run(Action::Paste, handed());
        let pasted = format!("{PROMPT} {COMMAND}");
        let (_told, echoed) = until_drawn(&mut router, &news, handed(), "the paste", |drawn| {
            drawn.first().is_some_and(|row| *row == pasted)
        });
        assert_eq!(echoed, [pasted], "pasted, and not yet run");
        assert!(!router.input(Input::Key(named(NamedKey::Enter)), handed()));
        let waited_for = "what the command prints";
        let (_news, drawn) = until_drawn(&mut router, &news, handed(), waited_for, |drawn| {
            drawn.len() >= 3 && drawn.get(2).is_some_and(|row| row == PROMPT)
        });
        drop(router);
        until_the_shell_is_gone(&news);
        Some(drawn)
    });
    let Some(drawn) = drawn else {
        return;
    };

    assert_eq!(
        drawn,
        [&format!("{PROMPT} {COMMAND}"), PRINTED, PROMPT],
        "the command line pasted, what it printed, and the prompt again"
    );
    for line in &lines {
        assert!(!line.text.contains(PRINTED), "{line:?}");
        assert!(!line.text.contains("echo"), "{line:?}");
    }
}

// A shell Flux has a script for, as a test starts the real one.
struct Real {
    // How Flux knows one: by its program's name.
    name: &'static str,
    // The real one, where this machine has it. With none, the test has
    // said it is skipped.
    find: fn() -> Option<PathBuf>,
    // The person's own startup file, from the home. Flux draws a header
    // above a prompt in the place of theirs.
    their_file: &'static str,
    theirs: &'static str,
    // Lines of `sh` before it is started: what whoever runs the tests
    // may have set that would lead it to their own files is taken out,
    // and so is what it would print that is no person's.
    taken_out: &'static str,
    // The marks of an `exit` typed in the box: a reply to the ask that
    // went out with the line and one to the line, its start, and from
    // fish its end too, which zsh never says.
    says_of_exit: &'static [&'static str],
}

// Many a Linux has no zsh. The checks require one where they require a
// PTY.
fn zsh() -> Option<PathBuf> {
    let place = Path::new("/bin/zsh");
    or_skip(fs::metadata(place), |_| true)?.ok()?;
    Some(place.to_path_buf())
}

const ZSH: Real = Real {
    name: "zsh",
    find: zsh,
    their_file: ".zshrc",
    theirs: "unset HISTFILE\nPS1='flux-engine-pty> '\n",
    taken_out: "",
    says_of_exit: &["Reply", "Reply", "CommandStart"],
};

const FISH: Real = Real {
    name: "fish",
    find: flux_testpty::fish,
    their_file: ".config/fish/config.fish",
    theirs: "set -g fish_greeting\nfunction fish_prompt; echo 'flux-engine-pty> '; end\n",
    taken_out: "unset XDG_CONFIG_HOME XDG_DATA_HOME XDG_STATE_HOME XDG_CACHE_HOME\n",
    says_of_exit: &["Reply", "Reply", "CommandStart", "CommandEnd"],
};

fn oldest_bash() -> Option<PathBuf> {
    let oldest = flux_testpty::bashes()
        .into_iter()
        .min_by_key(|bash| bash.version)?;
    Some(oldest.program)
}

fn newest_bash() -> Option<PathBuf> {
    let newest = flux_testpty::bashes()
        .into_iter()
        .max_by_key(|bash| bash.version)?;
    Some(newest.program)
}

// A Mac's own bash says at each start that zsh is the shell now.
const fn bash(find: fn() -> Option<PathBuf>) -> Real {
    Real {
        name: "bash",
        find,
        their_file: ".bashrc",
        theirs: "unset HISTFILE\nPS1='flux-engine-pty> '\n",
        taken_out: "BASH_SILENCE_DEPRECATION_WARNING=1; export BASH_SILENCE_DEPRECATION_WARNING\n",
        says_of_exit: &["Reply", "Reply", "CommandStart"],
    }
}

const OLDEST_BASH: Real = bash(oldest_bash);
const NEWEST_BASH: Real = bash(newest_bash);

// Named as the shell is, as that is how Flux knows one: it has a
// made-up home, and becomes the real shell with what Flux set and
// handed it. A `ZDOTDIR` of whoever runs the tests is not Flux's, and
// is taken out.
fn script_for(shell: &Real, real: &Path, home: &Path, scripts: &Path) -> String {
    let [real, home, scripts] = [real, home, scripts].map(|path| {
        let path = path.to_str().expect("a path that is text");
        assert!(!path.contains('\''), "{path} cannot be quoted");
        path
    });
    let taken_out = shell.taken_out;
    format!(
        "#!/bin/sh\n\
         HOME='{home}'; export HOME\n\
         case \"$ZDOTDIR\" in '{scripts}'/*) ;; *) unset ZDOTDIR ;; esac\n\
         {taken_out}\
         exec '{real}' \"$@\"\n"
    )
}

// What the reader's thread logs is its own, and no test's: so the
// wake, which is called on that thread, hands on what it has logged
// so far. Wakes are merged, the one of a shell's end among them: what
// is logged after the last take may be handed on by no wake.
fn with_a_real_zsh(
    test: &Path,
    after_the_scripts_are_written: impl FnOnce(&Path),
) -> Option<(Router, Receiver<PaneId>, Receiver<Vec<Line>>)> {
    with_a_real_zsh_and(test, |start| start, after_the_scripts_are_written)
}

// The same, with what else the state is made from.
fn with_a_real_zsh_and(
    test: &Path,
    with: impl FnOnce(StateStart) -> StateStart,
    after_the_scripts_are_written: impl FnOnce(&Path),
) -> Option<(Router, Receiver<PaneId>, Receiver<Vec<Line>>)> {
    with_a_real(&ZSH, test, with, after_the_scripts_are_written)
}

fn with_a_real(
    shell: &Real,
    test: &Path,
    with: impl FnOnce(StateStart) -> StateStart,
    after_the_scripts_are_written: impl FnOnce(&Path),
) -> Option<(Router, Receiver<PaneId>, Receiver<Vec<Line>>)> {
    let real = (shell.find)()?;
    let (home, bin, scripts) = (test.join("home"), test.join("bin"), test.join("scripts"));
    let theirs = home.join(shell.their_file);
    fs::create_dir_all(theirs.parent()?).expect("a home");
    fs::create_dir_all(&bin).expect("a folder for the program");
    fs::write(theirs, shell.theirs).expect("their file is written");
    let program = bin.join(shell.name);
    let script = script_for(shell, &real, &home, &scripts);
    fs::write(&program, script).expect("the script is written");
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755))
        .expect("the script may be run");

    let marks = MarkedShells::of(&program, &scripts, None);
    assert!(marks.is_some(), "{} has a script", shell.name);
    after_the_scripts_are_written(&scripts);
    let (tell, news) = channel();
    let (say, said) = channel();
    let to_start = ShellToStart {
        program,
        login: false,
    };
    let sessions = ShellSessions::new(to_start, Some(home.clone()), marks, move |pane| {
        let (tell, say) = (tell.clone(), say.clone());
        Wake::new(move || {
            // A test that has ended hears no more of either.
            let _nobody_reads = say.send(logged_here());
            let _gone = tell.send(pane);
        })
    });
    let router = router_of(sessions, |shells| {
        let clipboard = Box::new(Holding(Held::Nothing));
        let start = start(&home, default_theme(), shells, clipboard);
        (with(start), handed())
    })?;
    Some((router, news, said))
}

// The folder each says, from the home of the test; and last, where the
// strip at the window's foot is shown, the one it says, which is that of the
// prompt that waits in the pane in focus. A tab's row, left of them, says
// one too.
fn headers(router: &Router) -> Vec<String> {
    let list = router.draw_list(handed());
    list.texts()
        .filter(|text| text.origin.x >= router.sidebar().room())
        .map(|text| text.content.clone())
        .filter(|text| text.starts_with(['~', '/']))
        .collect()
}

// Whether the box of the last pane drawn has a caret: the box has the keys,
// and no line is on its way. The box's mark is drawn before its line.
fn has_an_open_box(router: &Router) -> bool {
    let list = router.draw_list(handed());
    let mut grids = list.items().iter().rev().filter_map(|item| match item {
        Item::CellGrid(grid) => Some(grid),
        Item::Rect { .. } | Item::Shadow { .. } | Item::Text(_) | Item::Icon { .. } => None,
    });
    let has_a_caret = grids.next().is_some_and(|line| !line.fills.is_empty());
    let is_the_mark = |cell: &flux_drawlist::Cell| match &cell.text {
        CellText::Char(character) => MARK.chars().eq([*character]),
        CellText::Cluster(cluster) => **cluster == *MARK,
    };
    let has_the_mark = grids.next().is_some_and(|mark| {
        let cells: Vec<_> = mark.rows.iter().flat_map(|row| &row.cells).collect();
        cells.len() == 1 && cells.iter().all(|cell| is_the_mark(cell))
    });
    has_a_caret && has_the_mark
}

// The strip at the window's foot, which says the folder and the branch of the
// prompt that waits.
fn with_the_strip(start: StateStart) -> StateStart {
    StateStart {
        footer: Footer {
            show: true,
            muted: false,
        },
        ..start
    }
}

// How tall it is.
const STRIP: f32 = 46.0;

// At an open prompt, with these headers over it; and where the strip is
// shown, its own is the last.
fn is_at_prompt(router: &Router, headers_said: &[&str]) -> bool {
    has_an_open_box(router) && headers(router) == headers_said
}

// A command and then `exit`, typed as keys to a real shell: what
// Flux's own code logged on the shell's thread meanwhile.
fn logged_of_a_command_and_an_exit(
    shell: &Real,
    test: &Path,
    after_the_scripts_are_written: impl FnOnce(&Path),
) -> Option<Vec<Line>> {
    let (lines, on_this_thread) = logged_by(|| {
        let (mut router, news, said) =
            with_a_real(shell, test, |start| start, after_the_scripts_are_written)?;
        let _at_the_prompt = until(&mut router, &news, handed(), "a prompt", |router| {
            is_at_prompt(router, &[])
        });
        type_a_line(&mut router, COMMAND);
        let _at_the_next = until(&mut router, &news, handed(), "the next prompt", |router| {
            is_at_prompt(router, &["~"])
        });
        let drawn = rows(&router.draw_list(handed()));
        assert_eq!(drawn, [COMMAND, PRINTED], "nothing of their prompt");
        type_a_line(&mut router, "exit");
        let _ended = until(&mut router, &news, handed(), "the end", Router::quitting);
        drop(router);
        until_the_shell_is_gone(&news);
        Some(said.iter().flatten().collect::<Vec<Line>>())
    });
    let lines = lines?;
    for line in &on_this_thread {
        assert!(line.level > log::Level::Warn, "{line:?}");
    }
    Some(
        lines
            .into_iter()
            .filter(|line| line.target.starts_with("flux"))
            .collect(),
    )
}

// Which marks were read, in order, by their kinds. How many bytes
// the folder has, and how long the command took, are the machine's.
//
// The marks of `exit` itself may come after the last wake, so they are
// not asked for. All before it are handed on by the wake of its echo:
// the prompt it was typed at had been taken, so that one is due.
fn assert_each_mark_was_read(shell: &Real, lines: &[Line]) {
    let kinds: Vec<&str> = lines
        .iter()
        .filter(|line| line.text.starts_with("a shell's mark at"))
        .map(|line| {
            assert_eq!(line.level, log::Level::Debug, "{line:?}");
            let (_, mark) = line.text.split_once(": ").expect("a place, then a mark");
            mark.split([' ', '(']).next().expect("a kind")
        })
        .collect();
    let of_exit = kinds.strip_prefix(
        [
            "Folder",
            "Names",
            "PromptStart",
            "PromptEnd",
            // To the ask that went out with the line, and to the line.
            "Reply",
            "Reply",
            "CommandStart",
            "CommandEnd",
            "PromptStart",
            "PromptEnd",
        ]
        .as_slice(),
    );
    assert!(
        of_exit.is_some_and(|rest| shell.says_of_exit.starts_with(rest)),
        "a prompt, a command and a prompt: {kinds:?}"
    );
    for line in lines {
        for unsaid in ["echo", PRINTED, "flux=", "home"] {
            assert!(!line.text.contains(unsaid), "{unsaid}: {line:?}");
        }
    }
}

#[test]
fn a_panes_terminal_reads_the_marks_of_the_real_zsh_the_engine_started_for_it() {
    let test = Scratch::for_this_test(&[]);
    if let Some(lines) = logged_of_a_command_and_an_exit(&ZSH, test.path(), |_| {}) {
        assert_each_mark_was_read(&ZSH, &lines);
    }
}

// The same of a fish, where the machine has one: its own script, its
// own two keys, and the line typed in the box runs all the same.
#[test]
fn a_panes_terminal_reads_the_marks_of_the_real_fish_the_engine_started_for_it() {
    let test = Scratch::for_this_test(&[]);
    if let Some(lines) = logged_of_a_command_and_an_exit(&FISH, test.path(), |_| {}) {
        assert_each_mark_was_read(&FISH, &lines);
    }
}

// The same of bash: of the oldest this machine has, which is typed its
// line key by key where it is older than 4, and of the newest.
#[test]
fn a_panes_terminal_reads_the_marks_of_each_real_bash_the_engine_started_for_it() {
    let test = Scratch::for_this_test(&[]);
    let one_bash = oldest_bash() == newest_bash();
    for (shell, folder) in [(&OLDEST_BASH, "oldest"), (&NEWEST_BASH, "newest")] {
        if one_bash && folder == "newest" {
            continue;
        }
        let lines = logged_of_a_command_and_an_exit(shell, &test.path().join(folder), |_| {});
        if let Some(lines) = lines {
            assert_each_mark_was_read(shell, &lines);
        }
    }
}

// The whole way, with nothing made up but the home: `cd` in the one
// pane, the mark zsh sends of it, the pane's folder, and the shell of a
// split started there, whose own first mark says where it is. By the
// link both came by, and not by where that leads.
#[test]
fn a_split_after_cd_through_a_link_in_a_real_zsh_starts_a_shell_that_says_the_link() {
    let test = Scratch::for_this_test(&[]);
    let home = test.path().join("home");
    fs::create_dir_all(home.join("led-to")).expect("a folder to go to");
    symlink("led-to", home.join("link")).expect("a link to it");
    // Its wake hands on what is logged, which must be caught by then.
    let (_ran, _lines) = logged_by(|| {
        let (mut router, news, _said) = with_a_real_zsh_and(test.path(), with_the_strip, |_| {})?;
        let _at_the_prompt = until(&mut router, &news, handed(), "a header", |router| {
            is_at_prompt(router, &["~"])
        });
        type_a_line(&mut router, "cd link");
        let _moved = until(&mut router, &news, handed(), "the folder", |router| {
            is_at_prompt(router, &["~", "~/link"])
        });
        router.run(Action::SplitRight, handed());
        // The new pane has the focus, and the strip says nothing of it
        // until its shell says where it is.
        assert_eq!(headers(&router), ["~"]);
        let _another = until(&mut router, &news, handed(), "the split's own", |router| {
            headers(router).len() == 2
        });
        assert_eq!(headers(&router), ["~", "~/link"]);
        let folders: Vec<Option<PathBuf>> = router
            .tabs()
            .current_tab()
            .into_iter()
            .flat_map(|tab| tab.pane_ids().into_iter().filter_map(|id| tab.pane(id)))
            .map(|pane| pane.folder().map(Path::to_path_buf))
            .collect();
        let link = Some(home.join("link"));
        assert_eq!(folders, [link.clone(), link]);
        drop(router);
        until_the_shell_is_gone(&news);
        Some(())
    });
}

// Reads each branch as it is asked, and has the test tell of it: the
// thread that does it in Flux has a test of its own.
#[derive(Debug)]
struct ReadsAtOnce(Sender<BranchRead>);

impl EngineBranches for ReadsAtOnce {
    fn ask(&mut self, asked: BranchAsked) {
        let folder = Path::new(OsStr::from_bytes(asked.folder.as_bytes()));
        let branch = flux_git::branch(folder).expect("git's files are whole");
        let read = BranchRead {
            pane: asked.pane,
            told: BranchTold {
                prompt: asked.prompt,
                folder: asked.folder,
                branch: branch.map(Into::into),
            },
        };
        self.0.send(read).expect("the test listens");
    }
}

// The branch each header says, where it says one; and last the one the strip
// says, as a header would say it.
fn branches(router: &Router) -> Vec<String> {
    let list = router.draw_list(handed());
    let in_the_strip = |text: &&Text| {
        text.origin.x >= router.sidebar().room() && text.origin.y >= WINDOW.size.height - STRIP
    };
    let of_the_strip = list
        .texts()
        .filter(in_the_strip)
        .filter(|text| !text.content.starts_with(['~', '/']))
        .map(|text| format!("git:({})", text.content));
    let of_headers = list
        .texts()
        .map(|text| text.content.clone())
        .filter(|text| text.starts_with("git:("));
    of_headers.chain(of_the_strip).collect()
}

#[test]
fn a_command_that_changes_the_branch_in_a_real_zsh_keeps_its_own_and_the_next_prompt_has_the_new() {
    let test = Scratch::for_this_test(&[]);
    let git = test.path().join("home/repo/.git");
    fs::create_dir_all(&git).expect("a folder");
    fs::write(git.join("HEAD"), "ref: refs/heads/main\n").expect("git's file");
    // Its wake hands on what is logged, which must be caught by then.
    let (_ran, _lines) = logged_by(|| {
        let (tell, reads) = channel();
        let reading = |start| StateStart {
            branches: Box::new(ReadsAtOnce(tell)),
            ..with_the_strip(start)
        };
        let (mut router, news, _said) = with_a_real_zsh_and(test.path(), reading, |_| {})?;
        for (prompts, typed, expected) in [
            (1, None, &[][..]),
            (2, Some("cd repo"), &["git:(main)"]),
            (
                3,
                Some("echo ref: refs/heads/x > .git/HEAD"),
                &["git:(main)", "git:(x)"],
            ),
        ] {
            if let Some(line) = typed {
                type_a_line(&mut router, line);
            }
            let _news = until(&mut router, &news, handed(), "a prompt", |router| {
                has_an_open_box(router) && headers(router).len() == prompts
            });
            for read in reads.try_iter() {
                let _drawn = router.hear(News::Branch(read), handed());
            }
            assert_eq!(branches(&router), expected);
        }
        drop(router);
        until_the_shell_is_gone(&news);
        Some(())
    });
}

// A zsh started by files that are gone would read none of the
// person's own, and draw a prompt of the system's.
#[test]
fn a_real_zsh_whose_scripts_were_removed_since_the_start_has_them_and_its_own_files_again() {
    let test = Scratch::for_this_test(&[]);
    let lines = logged_of_a_command_and_an_exit(&ZSH, test.path(), |scripts| {
        fs::remove_dir_all(scripts).expect("the scripts are removed");
    });
    if let Some(lines) = lines {
        assert_each_mark_was_read(&ZSH, &lines);
    }
}

// A real zsh and the box over it, with the clock going as the engine has it
// go: an ask goes out by it.
struct Road {
    router: Router,
    news: Receiver<PaneId>,
}

impl Road {
    fn until(&mut self, waited_for: &str, done: impl Fn(&Self) -> bool) {
        let began = Instant::now();
        while !done(self) {
            assert!(
                began.elapsed() < DEADLINE,
                "{waited_for} never came: over the box {:#?}, in it {:?}",
                self.above(),
                self.in_the_box()
            );
            if let Ok(pane) = self.news.recv_timeout(Duration::from_millis(5)) {
                let _drawn = self.router.hear(News::Shell(pane), handed());
            }
            let _drawn = self.router.tick(Instant::now());
        }
    }

    fn types(&mut self, text: &str) {
        for input in keys_for(text) {
            let _drawn = self.router.input(input, handed());
        }
    }

    // Lines, with Shift+Enter between two.
    fn types_lines(&mut self, lines: &[&str]) {
        for (nth, line) in lines.iter().enumerate() {
            if nth > 0 {
                let shift = |shift| {
                    Input::Modifiers(Modifiers {
                        shift,
                        ..Modifiers::default()
                    })
                };
                for input in [
                    shift(true),
                    Input::Key(named(NamedKey::Enter)),
                    shift(false),
                ] {
                    let _drawn = self.router.input(input, handed());
                }
            }
            self.types(line);
        }
    }

    fn enters(&mut self, line: &str) {
        type_a_line(&mut self.router, line);
    }

    // What the box then holds.
    fn up(&mut self) -> String {
        let up = Input::Key(named(NamedKey::ArrowUp));
        let _drawn = self.router.input(up, handed());
        self.in_the_box().expect("a box")
    }

    fn hears(&mut self, found: &Receiver<Found>) {
        let found = found.recv_timeout(DEADLINE).expect("it is told");
        assert!(!self.router.hear(News::History(found), handed()));
    }

    fn presses_tab(&mut self, answers: &Receiver<CompletionFound>) {
        let _not_yet = self
            .router
            .input(Input::Key(named(NamedKey::Tab)), handed());
        let began = Instant::now();
        let answer = loop {
            match answers.recv_timeout(Duration::from_millis(5)) {
                Ok(answer) => break answer,
                Err(RecvTimeoutError::Timeout) => {
                    assert!(
                        began.elapsed() < DEADLINE,
                        "it is told; the box holds {:?}",
                        self.in_the_box()
                    );
                    if let Ok(pane) = self.news.try_recv() {
                        let _drawn = self.router.hear(News::Shell(pane), handed());
                    }
                    let _drawn = self.router.tick(Instant::now());
                }
                Err(RecvTimeoutError::Disconnected) => {
                    panic!("it is told; the box holds {:?}", self.in_the_box())
                }
            }
        };
        assert!(self.router.hear(News::Completion(answer), handed()));
    }

    fn holds_ctrl_and_types(&mut self, letter: &str) {
        let held = |control| {
            Input::Modifiers(Modifiers {
                control,
                ..Modifiers::default()
            })
        };
        for input in [held(true), Input::Key(typed(letter)), held(false)] {
            let _drawn = self.router.input(input, handed());
        }
    }

    fn is_open(&self) -> bool {
        has_an_open_box(&self.router) && self.has_a_box()
    }

    // Its rows end a little over the foot of the one pane, with a line between.
    fn has_a_box(&self) -> bool {
        let foot = WINDOW.size.height - 9.0;
        self.router
            .draw_list(handed())
            .clipped()
            .any(|(item, clip)| {
                matches!(item, Item::CellGrid(_))
                    && clip.is_some_and(|clip| (clip.bottom() - foot).abs() < 0.01)
            })
    }

    fn split(&self) -> (Vec<String>, Option<String>) {
        let mut grids = grids(&self.router.draw_list(handed()));
        let line = if self.has_a_box() { grids.pop() } else { None };
        let rows = grids.into_iter().flatten().collect();
        (rows, line.map(|line| line.join("\n")))
    }

    fn above(&self) -> Vec<String> {
        self.split().0
    }

    fn in_the_box(&self) -> Option<String> {
        self.split().1
    }

    fn last_above(&self) -> String {
        self.above().pop().unwrap_or_default()
    }

    // A command, and all until the prompt after it, under which this is the
    // last thing printed.
    fn runs(&mut self, line: &str, printed: &str) {
        self.enters(line);
        // The same line may already be the last one printed, from an
        // earlier run of it: the box is empty only once this run ends.
        self.until(printed, |road| {
            road.is_open()
                && road.in_the_box().as_deref() == Some("")
                && road.last_above() == printed
        });
    }

    // A command that waits for a key, once it does.
    fn starts(&mut self, line: &str, shown: &str) {
        self.enters(line);
        self.until(shown, |road| {
            !road.is_open() && road.above().iter().any(|row| row == shown)
        });
    }
}

// As a person has it, from the first key to `exit`.
#[test]
fn a_box_over_a_real_zsh_takes_lines_and_gives_the_keys_to_whatever_else_reads_them() {
    let test = Scratch::for_this_test(&[]);
    let (said, lines) = logged_by(|| {
        let (router, news, said) = with_a_real_zsh(test.path(), |_| {})?;
        let mut road = Road { router, news };
        road.until("an open box", Road::is_open);

        road.types("echo one");
        assert_eq!(road.in_the_box().as_deref(), Some("echo one"));
        assert_eq!(road.above(), [""; 0], "and no echo of it");
        road.enters("");
        road.until("one", |road| road.is_open() && road.last_above() == "one");
        assert_eq!(road.above(), ["echo one", "one"]);
        road.runs("echo two", "two");

        typed_ahead(&mut road);

        road.types("echo junk");
        let prompts = headers(&road.router).len();
        road.holds_ctrl_and_types("c");
        assert_eq!(road.in_the_box().as_deref(), Some(""));
        road.until("another prompt", |road| {
            road.is_open() && headers(&road.router).len() > prompts
        });
        assert!(!road.above().iter().any(|row| row.contains("junk")));

        other_readers(&mut road);

        road.enters("exit");
        road.until("the end", |road| road.router.quitting());
        drop(road.router);
        until_the_shell_is_gone(&road.news);
        Some(said.iter().flatten().collect::<Vec<Line>>())
    });
    for line in lines.iter().chain(&said.unwrap_or_default()) {
        if line.target.starts_with("flux") {
            for unsaid in ["echo", "junk", "ahead", "vared"] {
                assert!(!line.text.contains(unsaid), "{line:?}");
            }
        }
    }
}

// What is typed while a command runs goes to it, and what none read is in
// the box, before what was typed there since. A whole line among it ran.
fn typed_ahead(road: &mut Road) {
    road.enters("sleep 0.3");
    road.until("the command", |road| !road.is_open());
    road.types("echo ahead");
    road.until("the box", Road::is_open);
    road.types(" more");
    road.until("what was typed ahead", |road| {
        road.in_the_box().as_deref() == Some("echo ahead more")
    });
    road.runs("", "ahead more");

    road.enters("sleep 0.3");
    road.enters("echo first");
    road.types("echo second");
    road.until("the first and the second line", |road| {
        road.is_open()
            && road.last_above() == "first"
            && road.in_the_box().as_deref() == Some("echo second")
    });
    road.runs("", "second");
    let above = road.above();
    assert!(
        !above.iter().any(|row| row.contains("133;")),
        "what Flux sends is not shown: {above:#?}"
    );
}

fn other_readers(road: &mut Road) {
    road.starts("v=old; vared -p 'edit ' v; echo is $v", "edit old");
    assert!(road.has_a_box());
    road.types("er");
    road.runs("", "is older");

    road.starts("for i in a b", "for>");
    road.types("do echo got-$i; done");
    road.runs("", "got-b");

    let alternate = r"printf '\e[?1049h\e[Halternate'; read -k1 -s; printf '\e[?1049l'; echo back";
    road.starts(alternate, "alternate");
    assert_eq!((road.above().len(), road.has_a_box()), (1, false));
    road.types("q");
    road.until("the main screen", |road| {
        road.is_open() && road.last_above() == "back"
    });

    road.starts(
        "for i in {1..60}; do echo row-$i; done; read -k1 -s",
        "row-60",
    );
    assert!(!road.has_a_box(), "the listing has the whole pane");
    road.types("q");
    road.until("the box again", Road::is_open);
    assert_eq!(road.last_above(), "row-60");
}

// What stands in for the clipboard of a test that copies more than once.
#[derive(Debug)]
struct OnTheBoard(Rc<RefCell<String>>);

impl EngineClipboard for OnTheBoard {
    fn read(&mut self) -> Result<Held, ClipboardError> {
        Ok(Held::Text(self.0.borrow().clone()))
    }

    fn write(&mut self, text: String) -> Result<(), ClipboardError> {
        *self.0.borrow_mut() = text;
        Ok(())
    }
}

// What a person puts in a box, and what it prints.
struct Lines {
    typed: &'static [&'static str],
    pasted: &'static str,
    printed: &'static [&'static str],
}

const SEVERAL_LINES: [Lines; 4] = [
    Lines {
        typed: &["for i in 1 2; do", "  echo got-$i", "done"],
        pasted: "",
        printed: &["got-1", "got-2"],
    },
    Lines {
        typed: &[],
        pasted: "greet() {\r\n\techo hello-$1\r\n}\r\ngreet you",
        printed: &["hello-you"],
    },
    Lines {
        typed: &["echo \"one", "two\""],
        pasted: "",
        printed: &["one", "two"],
    },
    // It is a tab still once it is run.
    Lines {
        typed: &[],
        pasted: "echo 'a\tb' |\n\ttr '\\t' '>'",
        printed: &["a>b"],
    },
];

// What the box held.
fn run_once(road: &mut Road, board: &RefCell<String>, lines: &Lines) -> String {
    let before = road.above().len();
    if lines.typed.is_empty() {
        lines.pasted.clone_into(&mut board.borrow_mut());
        road.router.run(Action::Paste, handed());
    } else {
        road.types_lines(lines.typed);
    }
    let held = road.in_the_box().expect("a box");
    assert!(held.contains('\n'), "{held}");
    assert_eq!(road.above().len(), before, "nothing runs before the Enter");
    road.enters("");
    let last = lines.printed.last().expect("it prints");
    road.until(last, |now| {
        now.is_open() && now.in_the_box().as_deref() == Some("") && now.last_above() == *last
    });
    let rows: Vec<&str> = held.split('\n').collect();
    assert_eq!(road.above()[before..], [&rows, lines.printed].concat());
    held
}

// Each is in the box until its one Enter, runs once, is drawn by zsh as it
// stood in the box, and is there again on Up: run once more, it does the
// same. All the while the box is of one height and another, and the shell's
// program is sent no signal of that.
#[test]
fn several_lines_typed_or_pasted_in_a_box_run_once_in_a_real_zsh_and_come_back_whole() {
    let test = Scratch::for_this_test(&[]);
    let board = Rc::new(RefCell::new(String::new()));
    let holding = |start| StateStart {
        clipboard: Box::new(OnTheBoard(Rc::clone(&board))),
        ..start
    };
    let Some((router, news, _said)) = with_a_real_zsh_and(test.path(), holding, |_| {}) else {
        return;
    };
    let mut road = Road { router, news };
    road.until("an open box", Road::is_open);
    road.runs("trap 'echo sig''nalled' WINCH; echo set", "set");
    let held = SEVERAL_LINES.map(|lines| run_once(&mut road, &board, &lines));

    for in_the_box in held.iter().rev() {
        // To it, and up over its rows to its first.
        for _ in in_the_box.split('\n') {
            assert_eq!(&road.up(), in_the_box);
        }
    }
    // The box is empty at the key, before the shell has heard of it: what
    // is sent before its next prompt is lost with what the interrupt drops.
    let prompts = headers(&road.router).len();
    road.holds_ctrl_and_types("c");
    road.until("another prompt", |now| {
        now.is_open()
            && now.in_the_box().as_deref() == Some("")
            && headers(&now.router).len() > prompts
    });
    let last = held.last().expect("a command");
    road.up();
    road.until("the command in the box", |now| {
        now.in_the_box().as_deref() == Some(last.as_str())
    });
    // One Enter runs the command walked to: a second, while that line is
    // still on its way, goes to the shell and can cut the submit. Its
    // first run left the same row last, and the box is empty at the key,
    // so more must be above: a new size told while it still runs signals
    // it, and not the shell.
    let above = road.above().len();
    road.enters("");
    road.until("a>b, run again", |now| {
        now.is_open() && now.above().len() > above && now.last_above() == "a>b"
    });
    assert_eq!(road.in_the_box().as_deref(), Some(""));
    let is_signalled = |now: &Road| now.above().iter().any(|row| row.contains("signalled"));
    assert!(!is_signalled(&road));
    road.router.resize(Size::new(900.0, 600.0), handed());
    road.until("a signal, for a new width", is_signalled);
    drop(road.router);
    until_the_shell_is_gone(&road.news);
}

// As its line editor begins it waits for as long as `hold` is there, reads
// all that was sent it meanwhile, and begins again at a new prompt: what an
// interrupt does to a line that came just before it, at a moment the test
// picks.
const ZSHRC_THAT_DROPS_WHAT_IT_IS_SENT: &str = "\
    unset HISTFILE\n\
    PS1='flux-engine-pty> '\n\
    zle-line-init() {\n\
      [[ -e $HOME/hold ]] || return 0\n\
      while [[ -e $HOME/hold ]]; do sleep 0.01; done\n\
      while read -t 0.3 -k 1 -s; do :; done\n\
      zle .send-break\n\
    }\n\
    zle -N zle-line-init\n";

// The shell says nothing of a line it never read: the line is in the box
// again once the next prompt has been asked, and runs once at the next
// Enter. Nothing here leans on which of two things is sooner, as the shell
// waits for the test before it drops the line.
#[test]
fn a_line_a_real_zsh_never_read_is_in_the_box_again_and_runs_once() {
    let test = Scratch::for_this_test(&[]);
    let home = test.path().join("home");
    let Some((router, news, _said)) = with_a_real_zsh(test.path(), |_| {
        fs::write(home.join(".zshrc"), ZSHRC_THAT_DROPS_WHAT_IT_IS_SENT).expect("their file");
    }) else {
        return;
    };
    let mut road = Road { router, news };
    road.until("an open box", Road::is_open);

    // The shell makes the file that holds it, as it runs the line: a box
    // is open before the first prompt, so a file made from here could hold
    // that one. The prompt after this is said to be open before their file
    // holds it.
    let hold = home.join("hold");
    road.runs("touch $HOME/hold; echo first", "first");
    assert!(hold.exists(), "the shell is held");
    let prompts = headers(&road.router).len();
    road.enters("echo kept");
    assert_eq!(road.in_the_box().as_deref(), Some("echo kept"));
    fs::remove_file(&hold).expect("the shell is let go");
    road.until("the line, in the box again", |now| {
        now.is_open()
            && headers(&now.router).len() > prompts
            && now.in_the_box().as_deref() == Some("echo kept")
    });
    assert_eq!(road.last_above(), "first", "it has not run");

    road.runs("", "kept");
    let ran = road.above().iter().filter(|row| *row == "kept").count();
    assert_eq!(ran, 1, "once: {:#?}", road.above());
    drop(road.router);
    until_the_shell_is_gone(&road.news);
}

const ZSHRC_WITH_A_HISTORY: &str = "\
    HISTFILE=$HOME/.zsh_history\n\
    HISTSIZE=100\n\
    SAVEHIST=100\n\
    setopt EXTENDED_HISTORY INC_APPEND_HISTORY\n";

// A command, from the shell to both files and back: the real worker over the
// two files of the made-up home, and a zsh that writes each command as it
// runs it, as one in another terminal does too.
#[test]
fn up_over_a_real_zsh_gives_the_commands_of_its_file_and_what_ran_since_once() {
    let test = Scratch::for_this_test(&[]);
    let home = test.path().join("home");
    let (own, shells) = (home.join("share/history"), home.join(".zsh_history"));
    fs::create_dir_all(&home).expect("a home");
    fs::write(&shells, ": 100:0;echo oldest\n: 200:0;echo before\n").expect("its history");
    // Its wake hands on what is logged, which must be caught by then.
    let (ran, lines) = logged_by(|| {
        let (file, wrote) = (shells.clone(), Wrote::Zsh);
        let files = HistoryFiles {
            folder: Some(home.join("share")),
            shells: Some(ShellsHistory { file, wrote }),
        };
        let (tell, found) = channel();
        let worker = HistoryWorker::start(files, move |read| {
            // A test that has ended hears no more.
            let _gone = tell.send(read);
        });
        let keeping = |start| StateStart {
            history: Box::new(worker),
            ..start
        };
        let (router, news, _said) = with_a_real_zsh_and(test.path(), keeping, |_| {
            fs::write(home.join(".zshrc"), ZSHRC_WITH_A_HISTORY).expect("their file");
        })?;
        let mut road = Road { router, news };
        road.hears(&found);
        road.until("an open box", Road::is_open);

        assert_eq!(road.up(), "echo before");
        road.enters("");
        road.runs("", "before");
        road.runs(" echo hushed", "hushed");
        assert_eq!(road.up(), "echo before", "it is there once");
        assert_eq!(road.up(), "echo oldest");

        // By now the shell's file has what ran here too.
        let mut end = fs::OpenOptions::new().append(true).open(&shells);
        let elsewhere = b": 9000000000:0;echo elsewhere\n";
        let written = end.as_mut().map(|end| end.write_all(elsewhere));
        assert!(matches!(written, Ok(Ok(()))), "{written:?}");
        road.holds_ctrl_and_types("u");
        road.up();
        road.hears(&found);
        road.holds_ctrl_and_types("u");
        for command in ["echo elsewhere", "echo before", "echo oldest"] {
            assert_eq!(road.up(), command);
        }
        drop(road.router);
        until_the_shell_is_gone(&road.news);
        Some(())
    });
    if ran.is_none() {
        return;
    }
    let of_its_own = fs::read_to_string(&own).expect("Flux's own file");
    assert!(of_its_own.ends_with(":0;echo before\n"), "{of_its_own}");
    assert_eq!(of_its_own.lines().count(), 1, "{of_its_own}");
    let of_the_shell = fs::read_to_string(&shells).expect("the shell's");
    assert!(of_the_shell.contains("echo hushed"), "{of_the_shell}");
    for line in lines.iter().filter(|line| line.target.starts_with("flux")) {
        for unsaid in ["echo", "hushed", "history\""] {
            assert!(!line.text.contains(unsaid), "{line:?}");
        }
    }
}

// What is typed, with a Tab after it; what the box then holds; and the file
// the command got.
const COMPLETED: [(&str, &str, &str); 6] = [
    (
        "got i",
        r"got it\'s\ \$\(cmd\)\;\`cmd\`.txt",
        "it's $(cmd);`cmd`.txt",
    ),
    (
        "got \"i",
        r#"got "it's \$(cmd);"\`"cmd"\`".txt""#,
        "it's $(cmd);`cmd`.txt",
    ),
    ("got 'b", r"got 'back'\\'slash!'", r"back\slash!"),
    ("got -", "got ./-n", "./-n"),
    ("got +", r"got ./+\!cmd", "./+!cmd"),
    ("got sub/d", "got sub/deep", "sub/deep"),
];

const ZSHRC_THAT_SAYS_WHAT_IT_GOT: &str = "\
    unset HISTFILE\n\
    got() { [[ -f $1 ]] && print -r -- \"got:$1\" }\n\
    cmd() { print ran > $HOME/ran }\n";

// The real worker, as the engine has it list a folder, and what it tells.
fn lists_folders() -> (LookupWorker<CompletionAsked>, Receiver<CompletionFound>) {
    let (tell, answers) = channel();
    let worker = LookupWorker::start(move |asked: CompletionAsked| {
        let Look::Folder(folder) = &asked.look else {
            panic!("only folders are asked for: {asked:?}");
        };
        let found = list(folder).ok().map(|listing| listing.found);
        // A test that has ended hears no more.
        let _gone = tell.send(CompletionFound { asked, found });
    });
    (worker, answers)
}

// The real folder worker on its thread, over a folder of names that a shell
// would act on, and a zsh that is given each as Flux wrote it.
#[test]
fn a_word_completed_by_a_tab_is_the_file_a_real_zsh_gets() {
    let test = Scratch::for_this_test(&[]);
    let home = test.path().join("home");
    let work = home.join("work dir");
    fs::create_dir_all(work.join("sub")).expect("a folder");
    for (_, _, name) in COMPLETED {
        fs::write(work.join(name), "").expect("a file");
    }
    for name in ["m a", "m$(cmd)"] {
        fs::write(work.join(name), "").expect("a file");
    }
    // Its wake hands on what is logged, which must be caught by then.
    let (ran, lines) = logged_by(|| {
        let (worker, answers) = lists_folders();
        let listing = |start| StateStart {
            completions: Box::new(worker),
            ..start
        };
        let (router, news, _said) = with_a_real_zsh_and(test.path(), listing, |_| {
            fs::write(home.join(".zshrc"), ZSHRC_THAT_SAYS_WHAT_IT_GOT).expect("their file");
        })?;
        let mut road = Road { router, news };
        road.until("an open box", Road::is_open);
        road.types("cd wo");
        road.presses_tab(&answers);
        assert_eq!(road.in_the_box().as_deref(), Some(r"cd work\ dir/"));
        let prompts = headers(&road.router).len();
        road.enters("");
        road.until("the prompt in the folder", |road| {
            road.is_open() && headers(&road.router).len() > prompts
        });
        for (typed, held, got) in COMPLETED {
            road.types(typed);
            road.presses_tab(&answers);
            assert_eq!(road.in_the_box().as_deref(), Some(held));
            road.runs("", &format!("got:{got}"));
        }
        // Two that share no more than is typed, so a menu of both: Tab, Down,
        // Enter puts the second in, and another Enter runs it.
        road.types("got 'm");
        road.presses_tab(&answers);
        for key in [NamedKey::ArrowDown, NamedKey::Enter] {
            let _drawn = road.router.input(Input::Key(named(key)), handed());
        }
        assert_eq!(road.in_the_box().as_deref(), Some("got 'm$(cmd)'"));
        road.runs("", "got:m$(cmd)");
        drop(road.router);
        until_the_shell_is_gone(&road.news);
        Some(())
    });
    if ran.is_none() {
        return;
    }
    assert!(!home.join("ran").exists(), "no name ran");
    for line in lines.iter().filter(|line| line.target.starts_with("flux")) {
        for unsaid in ["work dir", "cmd", "slash", "sub"] {
            assert!(!line.text.contains(unsaid), "{line:?}");
        }
    }
}
