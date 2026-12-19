//! The prompt drawn again after a change of width, as zsh's line
//! editor does on SIGWINCH: back to where it believes the prompt's
//! row is, clear to the end of the screen, draw it again. It believes
//! the prompt is laid out at the width it last drew at; the screen
//! has reflowed it to the new one. The terminal clears the prompt and
//! puts the cursor where zsh will look, so the prompt is drawn once,
//! and the output above it is kept.

use flux_testlog::{at, logged};
use log::Level;

use super::*;

/// A prompt of 25 characters: one row at 30 or 40 columns, two at
/// 20, three at 10.
const PROMPT: &str = "-> chores git:(master) x ";

/// What zsh sends when the screen's width changed: it last drew the
/// prompt at `drawn_at` columns, so the cursor (after it, nothing
/// typed) is as many rows below the prompt's first as the prompt
/// filled there, less one. It goes back up, clears to the end, and
/// draws the prompt again, marked.
fn zsh_redraws(state: &mut TerminalState, drawn_at: usize) {
    let below = PROMPT.chars().count() / drawn_at;
    let mut bytes = b"\r".to_vec();
    if below > 0 {
        bytes.extend(format!("\x1b[{below}A").bytes());
    }
    bytes.extend(b"\x1b[J");
    state.feed(&bytes);
    state.feed(A);
    state.feed(PROMPT.as_bytes());
    state.feed(B);
}

/// Two blocks run at a `$ ` prompt, three lines of output each, and
/// the shell waiting at `PROMPT`, 40 columns wide.
fn waiting() -> TerminalState {
    waiting_on(24)
}

/// [`waiting`], on a screen `rows` high.
fn waiting_on(rows: usize) -> TerminalState {
    let mut state = TerminalState::new(40, rows, 100, ResolvedTheme::default());
    for run in ["one", "two"] {
        let lines = [1, 2, 3].map(|n| format!("{run}-{n}"));
        let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
        cycle(&mut state, "$ ", run, &lines, 0);
    }
    state.feed(A);
    state.feed(PROMPT.as_bytes());
    state.feed(B);
    state
}

/// Every line in the history and on the screen, wrapped rows joined.
fn every_line(state: &TerminalState) -> String {
    let top = -i64::try_from(state.term.grid().history_size()).unwrap();
    let foot = i64::try_from(state.rows).unwrap();
    (top..foot)
        .filter(|&line| line == top || !state.row_wraps(line - 1))
        .map(|line| state.logical_line_text(line))
        .collect::<Vec<_>>()
        .join("\n")
}

/// The prompt shows once, every line of output is kept, and both
/// blocks are.
fn drawn_once(state: &TerminalState, after: &str) {
    let text = every_line(state);
    assert_eq!(
        text.matches("chores").count(),
        1,
        "{after}: the prompt once\n{text}"
    );
    for run in ["one", "two"] {
        for n in 1..=3 {
            let line = format!("{run}-{n}");
            assert!(text.contains(&line), "{after}: {line} kept\n{text}");
        }
    }
    let closed = state
        .tracker()
        .spans()
        .filter(|span| span.is_closed())
        .count();
    assert_eq!(closed, 2, "{after}: both blocks kept");
}

#[test]
fn narrower_then_wider_the_prompt_is_drawn_once_and_the_output_kept() {
    let mut state = waiting();
    let mut drawn_at = 40;
    for cols in [10, 40, 20, 30] {
        assert!(state.resize(cols, 24));
        zsh_redraws(&mut state, drawn_at);
        drawn_at = cols;
        drawn_once(&state, &format!("at {cols} columns"));
    }
}

/// A drag: the width changes several times before zsh draws once,
/// from where it drew last.
#[test]
fn widths_changed_before_zsh_draws_again_are_all_taken_back() {
    let mut state = waiting();
    for cols in [30, 20, 10] {
        assert!(state.resize(cols, 24));
    }
    zsh_redraws(&mut state, 40);
    drawn_once(&state, "dragged narrow");
    for cols in [20, 30, 40] {
        assert!(state.resize(cols, 24));
    }
    zsh_redraws(&mut state, 10);
    drawn_once(&state, "dragged wide again");
}

/// On a screen so short that the output is history above it, the
/// prompt is found as far up as it wraps, and drawn once. Wrong
/// build: the walk up stopped at the history's size counted as a row
/// on the screen, and the prompt's first rows were left behind.
#[test]
fn under_history_the_prompt_is_drawn_once() {
    let mut state = waiting_on(5);
    let mut drawn_at = 40;
    for cols in [10, 40, 20] {
        assert!(state.resize(cols, 5));
        zsh_redraws(&mut state, drawn_at);
        drawn_at = cols;
        drawn_once(&state, &format!("at {cols} columns"));
    }
}

/// A prompt on the screen's first row, with no history over it, is
/// found there: the walk up asks for no row over the top. Wrong
/// build: the row over the top read, and an error logged for it.
#[test]
fn a_prompt_on_the_first_row_reads_no_row_over_it() {
    let mut state = TerminalState::new(40, 24, 100, ResolvedTheme::default());
    state.feed(A);
    state.feed(PROMPT.as_bytes());
    state.feed(B);
    let ((), log) = logged(|| {
        assert!(state.resize(30, 24));
        zsh_redraws(&mut state, 40);
    });
    assert_eq!(at(&log, Level::Error), Vec::<&str>::new());
    assert_eq!(every_line(&state).matches("chores").count(), 1);
}
