//! Blocks carried through a change of width by their count of
//! logical lines from the cursor's: each keeps its own rows, exit
//! code and line, or is lost alone. Each test names the wrong build
//! it fails on.

use super::*;
use crate::spans::Ran;

/// A prompt's first line of 29 letters and a wide character: at 30
/// columns the character does not fit the row's last cell, and goes
/// to the next row, a spacer left in that cell.
fn wide_prompt() -> String {
    format!("{}漢 (main)", "p".repeat(29))
}

/// A block: a prompt of `first` and `$ ` (or `$ ` alone), `line`
/// submitted and echoed, `output` printed, exit `code`.
fn block(state: &mut TerminalState, first: Option<&str>, line: &str, output: &[&str], code: i32) {
    prompt(state, first);
    state.submitted(line);
    state.feed(format!("{line}\r\n").as_bytes());
    state.feed(C);
    for out in output {
        state.feed(format!("{out}\r\n").as_bytes());
    }
    state.feed(&d(code));
}

/// The waiting prompt: `first`, if given, then `$ `.
fn prompt(state: &mut TerminalState, first: Option<&str>) {
    state.feed(A);
    if let Some(first) = first {
        state.feed(format!("{first}\r\n").as_bytes());
    }
    state.feed(b"$ ");
    state.feed(B);
}

/// Each block's echo row (the row its prompt ends on) and exit code,
/// oldest first.
fn echoes(state: &TerminalState) -> Vec<(String, Option<i32>)> {
    state
        .tracker
        .entries()
        .map(|entry| {
            let echo = entry
                .span
                .prompt_end
                .map_or_else(String::new, |(row, _)| state.debug_row_text_abs(row));
            (echo, entry.span.exit_code)
        })
        .collect()
}

fn mine(echo: &str, code: i32) -> (String, Option<i32>) {
    (echo.to_string(), Some(code))
}

/// A wide character at the new edge in a prompt's first line: a
/// spacer takes the row's last cell, and the text read must pass
/// over it, or no block reads as it did. Every block keeps its own
/// echo and exit code, narrower and wider again. Wrong build: the
/// read that takes the spacer for a blank (every block lost).
#[test]
fn a_wide_character_at_the_new_edge_of_a_prompt_keeps_every_block() {
    let mut state = TerminalState::new(80, 10, 100, ResolvedTheme::default());
    let first = wide_prompt();
    block(&mut state, Some(&first), "make", &["out 0"], 1);
    block(&mut state, Some(&first), "pwd", &["out 1"], 2);
    prompt(&mut state, Some(&first));
    for cols in [30, 80] {
        state.resize(cols, 10);
        let want = [mine("$ make", 1), mine("$ pwd", 2)];
        assert_eq!(echoes(&state), want, "at {cols} columns");
    }
}

/// Output with a wide character that a narrower screen carries over
/// a row's edge reads the same, so its block keeps its line. Wrong
/// build: the read that takes the spacer for a blank (the text hash
/// refuses the line).
#[test]
fn a_wide_character_carried_over_an_edge_keeps_its_line() {
    let mut state = TerminalState::new(80, 10, 100, ResolvedTheme::default());
    let out = format!("{}漢y", "x".repeat(29));
    block(&mut state, None, "make", &[&out], 0);
    prompt(&mut state, None);
    state.resize(30, 10);
    let kept: Vec<Ran> = state.tracker.entries().map(|e| e.ran.clone()).collect();
    let make = Ran::Kept {
        line: "make".into(),
        folder: None,
    };
    assert_eq!(kept, [make]);
}
