//! A real shell driven on a PTY as a user drives it: a command typed
//! at each prompt, the window perhaps dragged through some widths
//! first, and the terminal fed everything the shell prints.

use std::time::{Duration, Instant};

use crate::domain::Pty;
use crate::login_e2e::read_until;
use crate::pty::PtyEvent;
use crate::state::TerminalState;
use flux_types::ResolvedTheme;

/// The rows of the terminal and of the PTY: the width alone changes.
const ROWS: u16 = 24;

/// How long the shell is given to draw its prompt again after a drag.
const REDRAW: Duration = Duration::from_millis(300);

/// Lines to run, and the output of each: two lines, none, one.
pub(crate) const RUNS: [(&str, &[&str]); 3] = [
    ("printf 'x\\ny\\n'", &["x", "y"]),
    ("true", &[]),
    ("printf 'z\\n'", &["z"]),
];

/// The widths a window is dragged through at each prompt: narrow,
/// narrower than a line, wide, and back.
pub(crate) const DRAGGED: [u16; 4] = [20, 5, 60, 80];

/// Type each of `commands` at `pty`'s shell when it waits at a prompt,
/// then `exit`; before each, drag the window through `widths` and
/// take what the shell draws again. The terminal, fed all the shell
/// printed, once the shell has left. Each line waits for a prompt the
/// last did not: the shell has run it.
pub(crate) fn drive(
    mut pty: Box<dyn Pty + Send>,
    commands: &[&str],
    widths: &[u16],
) -> TerminalState {
    let mut state = TerminalState::new(80, usize::from(ROWS), 1000, ResolvedTheme::default());
    let mut waited = None;
    for line in commands.iter().chain(&["exit"]) {
        read_until(pty.as_ref(), |bytes| {
            state.process_bytes(bytes, Instant::now());
            state
                .tracker_live_prompt()
                .is_some_and(|now| Some(now) != waited)
        });
        drag(pty.as_mut(), &mut state, widths);
        waited = state.tracker_live_prompt();
        pty.write(format!("{line}\r").as_bytes())
            .expect("the shell takes what is typed");
    }
    read_until(pty.as_ref(), |bytes| {
        state.process_bytes(bytes, Instant::now());
        false
    });
    state
}

/// Give the terminal and the PTY each of `widths` in turn, as a
/// window dragged through them, then take what the shell draws again.
fn drag(pty: &mut dyn Pty, state: &mut TerminalState, widths: &[u16]) {
    if widths.is_empty() {
        return;
    }
    for &cols in widths {
        assert!(state.resize(usize::from(cols), usize::from(ROWS)));
        pty.resize(cols, ROWS).expect("the PTY takes a new size");
    }
    let until = Instant::now() + REDRAW;
    while Instant::now() < until {
        for event in pty.read_events() {
            match event {
                PtyEvent::Output(bytes) => state.process_bytes(&bytes, Instant::now()),
                PtyEvent::Exited => panic!("the shell left as the window was dragged"),
            }
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// `state` holds a block for each of `runs` (a line and its output),
/// ended, in order, as a shell Flux heads leaves it: the line alone
/// on its first row, no prompt drawn (it ends where it starts), a
/// blank row over it for the heading, and the output under it.
pub(crate) fn assert_headed(state: &TerminalState, runs: &[(&str, &[&str])]) {
    let spans = state.debug_spans();
    let closed: Vec<_> = spans.iter().filter(|span| span.is_closed()).collect();
    assert_eq!(closed.len(), runs.len(), "every block kept: {spans:?}");
    for (span, (line, output)) in closed.into_iter().zip(runs) {
        assert_eq!(state.debug_row_text_abs(span.prompt_start), *line);
        let no_prompt = Some((span.prompt_start, 0));
        assert_eq!(span.prompt_end, no_prompt, "{line}: no prompt drawn");
        let over = state.debug_row_text_abs(span.prompt_start - 1);
        assert_eq!(over, "", "{line}: the row over it");
        let rows: Vec<String> = (span.prompt_start + 1..span.end.unwrap())
            .map(|row| state.debug_row_text_abs(row))
            .collect();
        assert_eq!(rows, *output, "{line}: its output");
    }
}
