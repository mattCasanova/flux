// Clippy counts only what is under `#[cfg(test)]` as test code:
// without it, it refuses this test and the panics it uses.
#![cfg(test)]

// The tests of the join: the engine's own maker starts a real shell
// on a real PTY, the shell's wake says which pane has something,
// that pane draws the shell's prompt, and what is typed in the
// window reaches the shell. Where no PTY opens they are skipped
// (`flux-testpty`).
//
// The shell is `/bin/sh` and never the person's own. The maker is
// handed a program and no environment, so the program it is handed
// is a script, in a folder made for the test, that sets a made-up
// home and a fixed prompt, takes out what names a file to read at
// the start, and becomes `/bin/sh`.
//
// Each test waits for news up to a deadline: none sleeps for a
// while and hopes.

use std::cell::Cell;
use std::error::Error as _;
use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;
use std::rc::Rc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::time::{Duration, Instant};

use flux_config::Config;
use flux_drawlist::{CellText, DrawList, Item};
use flux_engine::{
    EngineShell, Handed, MakeShell, News, NoShell, Router, ShellSessions, ShellStart, ShellToStart,
    StateStart, Wake, WindowShape,
};
use flux_input::{Input, Key, KeyInput, NamedKey, Press};
use flux_keys::Keymap;
use flux_math::{Padding, Size};
use flux_mux::PaneId;
use flux_shellsession::StartError;
use flux_testdir::Scratch;
use flux_testlog::logged_by;
use flux_testpty::or_skip;
use flux_testscene::{HalfItsSize, KEYBOARD, TERMINAL_FONT, default_theme, named, typed};

const PROMPT: &str = "flux-engine-pty>";
// What the test types, and what the shell then prints on a row of
// its own.
const COMMAND: &str = "echo typed-here";
const PRINTED: &str = "typed-here";
const SCRIPT: &str = "shell-for-the-test";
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
        now: Instant::now(),
    }
}

fn start(home: &Path, shells: Box<dyn MakeShell>) -> StateStart {
    StateStart {
        window: WINDOW,
        keymap: Keymap::defaults(),
        keyboard: KEYBOARD,
        home: Some(home.to_path_buf()),
        theme: default_theme(),
        sidebar: Config::default().sidebar,
        padding: Padding::NONE,
        terminal: TERMINAL_FONT,
        shells,
    }
}

fn rows(list: &DrawList) -> Vec<String> {
    let mut rows = Vec::new();
    for (item, _) in list.clipped() {
        let Item::CellGrid(grid) = item else {
            continue;
        };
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
    }
    rows
}

// Each wake is news of its pane, handed to the router as the engine
// hands it, until the pane draws what is waited for. A wake that
// never came would leave this waiting to its deadline. The news it
// took, and the rows then drawn.
fn until_drawn<D>(
    router: &mut Router,
    news: &Receiver<PaneId>,
    waited_for: &str,
    done: D,
) -> (Vec<PaneId>, Vec<String>)
where
    D: Fn(&[String]) -> bool,
{
    let began = Instant::now();
    let mut told = Vec::new();
    loop {
        let drawn = rows(&router.draw_list(handed()));
        if done(&drawn) {
            return (told, drawn);
        }
        let left = DEADLINE.saturating_sub(began.elapsed());
        match news.recv_timeout(left) {
            Ok(pane) => {
                told.push(pane);
                let _changed = router.hear(News::Shell(pane), handed());
            }
            Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => {
                panic!("{waited_for} was never drawn; news of {told:?}; drawn: {drawn:#?}")
            }
        }
    }
}

fn until_the_prompt_is_drawn(router: &mut Router, news: &Receiver<PaneId>) -> Vec<PaneId> {
    let (told, _drawn) = until_drawn(router, news, "the prompt", |drawn| {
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
    let program = home.join(SCRIPT);
    fs::write(&program, script(home)).expect("the script is written");
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755))
        .expect("the script may be run");

    let (tell, news) = channel();
    let shell = ShellToStart {
        program,
        login: false,
    };
    let sessions = ShellSessions::new(shell, Some(home.to_path_buf()), move |pane| {
        let tell = tell.clone();
        Wake::new(move || {
            // A test that has ended hears no more wakes.
            let _gone = tell.send(pane);
        })
    });
    let skipped = Rc::new(Cell::new(false));
    let shells = Box::new(OrSkip {
        sessions,
        skipped: Rc::clone(&skipped),
    });
    let router = Router::new(start(home, shells), handed());
    (!skipped.get()).then_some((router, news))
}

#[test]
fn a_pane_draws_the_prompt_of_the_real_shell_the_engine_started_for_it() {
    let home = Scratch::for_this_test(&[]);
    let (ran, lines) = logged_by(|| {
        let (mut router, news) = with_a_real_shell(home.path())?;
        let pane = router.tabs().current_tab().map(flux_mux::Tab::focus);
        let told = until_the_prompt_is_drawn(&mut router, &news);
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
        let _at_the_prompt = until_the_prompt_is_drawn(&mut router, &news);
        for input in keys_for(COMMAND) {
            assert!(!router.input(input, handed()), "a key sent draws nothing");
        }
        assert!(!router.input(Input::Key(named(NamedKey::Enter)), handed()));
        let (_news, drawn) = until_drawn(&mut router, &news, "what the command prints", |drawn| {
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
