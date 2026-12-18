//! Blocks carried through a change of width by their count of
//! logical lines from the cursor's: each keeps its own rows, exit
//! code and line, or is lost alone. Each test names the wrong build
//! it fails on.

use log::Level;

use super::*;
use crate::spans::Ran;
use flux_testlog::{at, logged};

/// A prompt's first line of 29 letters and a wide character: at 30
/// columns the character does not fit the row's last cell, and goes
/// to the next row, a spacer left in that cell.
fn wide_prompt() -> String {
    format!("{}漢 (main)", "p".repeat(29))
}

/// A block: a prompt of `first` and `$ ` (or `$ ` alone), `line`
/// submitted and echoed, `output` printed, exit `code`.
pub(super) fn block(
    state: &mut TerminalState,
    first: Option<&str>,
    line: &str,
    output: &[&str],
    code: i32,
) {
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
pub(super) fn prompt(state: &mut TerminalState, first: Option<&str>) {
    state.feed(A);
    if let Some(first) = first {
        state.feed(format!("{first}\r\n").as_bytes());
    }
    state.feed(b"$ ");
    state.feed(B);
}

/// Each block's echo row (the row its prompt ends on) and exit code,
/// oldest first.
pub(super) fn echoes(state: &TerminalState) -> Vec<(String, Option<i32>)> {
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

pub(super) fn mine(echo: &str, code: i32) -> (String, Option<i32>) {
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
        git: None,
    };
    assert_eq!(kept, [make]);
}

/// The two-line prompt of the tests below.
const PROJ: Option<&str> = Some("/proj (main)");

/// Two output rows of 70 letters: three rows each at 30 columns.
fn wide_rows(tag: usize) -> [String; 2] {
    let wide = "x".repeat(70);
    [format!("out {tag} {wide}"), format!("out {tag} {wide}")]
}

/// A block of two wide rows under the two-line prompt for each line,
/// exit codes from 1.
fn wide_blocks(state: &mut TerminalState, lines: &[&str]) {
    for (tag, line) in lines.iter().enumerate() {
        let rows = wide_rows(tag);
        let code = i32::try_from(tag).unwrap() + 1;
        block(state, PROJ, line, &[&rows[0], &rows[1]], code);
    }
}

/// `make`, `pwd` and `ls` under a prompt of two lines that starts the
/// same each time, exit codes 1 to 3, then a waiting prompt, on 80 by
/// 10 with a scrollback of 10. Narrowed to 30, `make`'s header leaves
/// the top: it alone is lost, and each other block keeps its own echo
/// and exit code. Wrong build: master's search (`[("$ pwd", 1), ("$
/// ls", 2), ("$", 3)]`: each found one header down).
#[test]
fn a_header_cut_off_the_top_costs_only_its_own_block() {
    let mut state = TerminalState::new(80, 10, 10, ResolvedTheme::default());
    wide_blocks(&mut state, &["make", "pwd", "ls"]);
    prompt(&mut state, PROJ);
    state.resize(30, 10);
    assert_eq!(echoes(&state), [mine("$ pwd", 2), mine("$ ls", 3)]);
}

/// A running command prints its prompt's first line (`cat` of a log,
/// a nested shell): no block is found on that printed line, and each
/// keeps its own. The pair of the test above: that one fails a search
/// from the top, this one a search from the bottom. Wrong build: the
/// search run newest first (`[("$ pwd", 1), ("$ cat log", 2)]` and a
/// block on `logged`).
#[test]
fn a_prompt_line_printed_by_a_running_command_moves_no_block() {
    let mut state = TerminalState::new(80, 24, 100, ResolvedTheme::default());
    wide_blocks(&mut state, &["make", "pwd"]);
    prompt(&mut state, PROJ);
    state.submitted("cat log");
    state.feed(b"cat log\r\n");
    state.feed(C);
    state.feed(b"/proj (main)\r\nlogged\r\n");
    state.resize(30, 24);
    let running = ("$ cat log".to_string(), None);
    assert_eq!(
        echoes(&state),
        [mine("$ make", 1), mine("$ pwd", 2), running]
    );
}

/// zsh's mark after output with no final newline (`%`, spaces to the
/// edge, a carriage return) puts the next prompt inside a logical
/// line: that block has no count, and is lost alone at a change of
/// width (or, once kept by a cell offset, placed on its own rows).
/// Every block that starts on a line keeps its own echo and exit
/// code. Wrong build: master's search (`make` lost and each later
/// block showing the code of the one before).
#[test]
fn a_block_after_zshs_mark_costs_no_other_block_its_place() {
    let mut state = TerminalState::new(40, 20, 100, ResolvedTheme::default());
    prompt(&mut state, PROJ);
    state.submitted("curl api");
    state.feed(b"curl api\r\n");
    state.feed(C);
    state.feed(b"{\"ok\":true}");
    state.feed(format!("%{}\r", " ".repeat(39)).as_bytes());
    state.feed(&d(1));
    for (tag, line) in ["make", "pwd", "ls"].into_iter().enumerate() {
        let out = format!("out {tag}");
        block(
            &mut state,
            PROJ,
            line,
            &[&out],
            i32::try_from(tag).unwrap() + 2,
        );
    }
    prompt(&mut state, PROJ);
    let ((), log) = logged(|| {
        assert!(state.resize(60, 20));
    });
    let found = echoes(&state);
    let own = [
        mine("$ curl api", 1),
        mine("$ make", 2),
        mine("$ pwd", 3),
        mine("$ ls", 4),
    ];
    assert!(found.iter().all(|block| own.contains(block)), "{found:?}");
    for must in [&own[0], &own[2], &own[3]] {
        assert!(found.contains(must), "{found:?}");
    }
    if !found.contains(&own[1]) {
        let losses = at(&log, Level::Debug).join("\n");
        assert!(losses.contains("no offset 1,"), "{losses}");
    }
}

/// Each block's first line, as a grid line, and its exit code.
fn starts(state: &TerminalState) -> Vec<(i64, Option<i32>)> {
    let history = state.term.grid().history_size();
    state
        .tracker
        .entries()
        .map(|entry| {
            (
                state.tracker.line(history, entry.span.prompt_start),
                entry.span.exit_code,
            )
        })
        .collect()
}

/// Grok's G1, with the cursor on the screen's top row: `cat` printed
/// a line of three rows at 20 columns, and under it two `m`s of one
/// header and one output ran, with their own codes. A program moves
/// the cursor onto that line's second row, text after it. A wider
/// screen splits the line there (alacritty leaves the cursor a row of
/// its own), so each line under it is further down than its count
/// from the top. Each code stays on its own block's rows or is lost
/// with it. Wrong build: places under the split taken as counted (the
/// second `m`'s code on the first's rows).
#[test]
fn two_blocks_of_one_text_under_a_split_line_never_swap() {
    let mut state = TerminalState::new(20, 9, 100, ResolvedTheme::default());
    block(&mut state, None, "make", &["out 1"], 1);
    let ys = "y".repeat(50);
    block(&mut state, None, "cat", &["first", &ys, "z1"], 2);
    block(&mut state, None, "m", &["o"], 3);
    block(&mut state, None, "m", &["o"], 4);
    prompt(&mut state, None);
    state.submitted("top");
    state.feed(b"top\r\n");
    state.feed(C);
    state.feed(b"\x1b[1;11H");
    let own = [(3, Some(3)), (5, Some(4))];
    assert_eq!(starts(&state)[2..4], own);
    assert!(state.resize(80, 9));
    for (row, code) in starts(&state) {
        if let Some(&(own_row, _)) = own.iter().find(|(_, own_code)| *own_code == code) {
            assert_eq!(row, own_row, "code {code:?}");
        }
    }
}

/// Found by widths of 2 and 3 in the generated run: fewer rows, made
/// first in a change of width, cut the rows under the cursor through
/// `make`'s header, whose first prompt line wraps over three rows. Its
/// start is on the grid, its prompt's end not: it is lost as past the
/// grid, and nothing reads the rows that are gone. Wrong build: its
/// header read past the grid's foot (an error for each row read).
#[test]
fn a_header_cut_by_fewer_rows_is_past_the_grid() {
    let mut state = TerminalState::new(20, 12, 100, ResolvedTheme::default());
    block(&mut state, None, "ls", &[], 0);
    let first = "p".repeat(50);
    block(&mut state, Some(&first), "make", &["out"], 1);
    prompt(&mut state, None);
    state.feed(b"top\r\n");
    state.feed(C);
    state.feed(b"\x1b[2;1H");
    let (resized, log) = logged(|| state.resize(30, 3));
    assert!(resized);
    assert_eq!(at(&log, Level::Error), Vec::<&str>::new());
    assert!(
        at(&log, Level::Debug)
            .iter()
            .any(|line| line.contains("past the grid 2,")),
        "{log:?}"
    );
    // A header that ends at the grid's foot is whole, and is read.
    let mut state = TerminalState::new(20, 12, 100, ResolvedTheme::default());
    block(&mut state, None, "ls", &[], 0);
    block(&mut state, None, "pwd", &["/p"], 2);
    prompt(&mut state, None);
    state.feed(b"top\r\n");
    state.feed(C);
    state.feed(b"\x1b[2;1H");
    assert!(state.resize(30, 2));
    assert_eq!(echoes(&state), [mine("$ ls", 0), mine("$ pwd", 2)]);
}
