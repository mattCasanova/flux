//! Blocks around the cursor at a change of width: a cursor waiting to
//! wrap, a program that moved it up past blocks, rows a wider screen
//! cuts under it, a header cut at the top; and counts made wrong by
//! hand, which the checks must catch. Each test names the wrong build
//! it fails on.

use log::Level;

use super::reflow_count::{block, echoes, mine, prompt};
use super::*;
use crate::state::reflow::FoundBy;
use flux_testlog::{at, logged};

/// Each block's first row of output and exit code, oldest first.
fn outputs(state: &TerminalState) -> Vec<(String, Option<i32>)> {
    state
        .tracker
        .entries()
        .map(|entry| {
            let out = entry
                .span
                .output_start
                .map_or_else(String::new, |row| state.debug_row_text_abs(row));
            (out, entry.span.exit_code)
        })
        .collect()
}

/// A command submitted at the waiting prompt and started.
fn run(state: &mut TerminalState, line: &str) {
    state.submitted(line);
    state.feed(format!("{line}\r\n").as_bytes());
    state.feed(C);
}

/// The errors logged that say a count was wrong.
fn wrong_counts(log: &[(Level, String)]) -> usize {
    at(log, Level::Error)
        .iter()
        .filter(|line| line.contains("the count is wrong"))
        .count()
}

/// Two `make`s (output A, exit 1; B, exit 2) read, then a third (C,
/// exit 3) of the same height run before the change of width, and the
/// blocks placed by what was read, counted from the cursor where it
/// is now: each count is one block too low, on the same header and
/// other text. No exit code sits on another's output, and each wrong
/// count is logged. Wrong build: placement by the header alone (A's
/// code on B's rows).
#[test]
fn a_count_that_is_off_is_caught() {
    let mut state = TerminalState::new(80, 10, 100, ResolvedTheme::default());
    block(&mut state, None, "make", &["A"], 1);
    block(&mut state, None, "make", &["B"], 2);
    prompt(&mut state, None);
    let read = state.capture_span_fingerprints();
    run(&mut state, "make");
    state.feed(b"C\r\n");
    state.feed(&d(3));
    prompt(&mut state, None);
    assert!(state.resize(40, 10));
    let ((), log) = logged(|| state.reanchor_spans(read, FoundBy::Cursor));
    let own = [("A".to_string(), Some(1)), ("B".to_string(), Some(2))];
    let placed = outputs(&state);
    assert!(placed.iter().all(|block| own.contains(block)), "{placed:?}");
    assert_eq!(wrong_counts(&log), 2);
}

/// A running command's last line fills three rows to the edge, the
/// cursor waiting to wrap at the last column; a wider screen unwraps
/// it, on the main screen or under a full-screen program the command
/// starts there. Counted from the start of the cursor's logical line,
/// every block keeps its own echo and code. Wrong build: a count to
/// the cursor's row (under the program, one line too many before and
/// none after: every block counted a line high).
#[test]
fn a_cursor_waiting_to_wrap_is_counted_from_its_lines_start() {
    for under_a_program in [false, true] {
        let mut state = TerminalState::new(20, 10, 100, ResolvedTheme::default());
        block(&mut state, None, "make", &["out 1"], 1);
        block(&mut state, None, "pwd", &["out 2"], 2);
        prompt(&mut state, None);
        run(&mut state, "cat");
        state.feed("y".repeat(60).as_bytes());
        if under_a_program {
            state.feed(b"\x1b[?1049h");
        }
        assert!(state.resize(80, 10));
        if under_a_program {
            state.feed(b"\x1b[?1049l");
        }
        let running = ("$ cat".to_string(), None);
        let want = [mine("$ make", 1), mine("$ pwd", 2), running];
        assert_eq!(echoes(&state), want, "under a program: {under_a_program}");
    }
}

/// Output rows of 50 letters: two rows each at 30 columns.
fn long(letter: &str) -> String {
    letter.repeat(50)
}

/// A running `make` moves the cursor up past its own start, to the
/// echo row of `pwd` (a redraw without the alternate screen), then
/// the width changes: its block, under the cursor, keeps its place,
/// and so does the finished `make` above it with the same header,
/// with its own code. Wrong builds: an unsigned count (the block under
/// the cursor counted as far above it, onto the other `make`); the
/// cursor's line found by the cursor, which a narrower screen stops
/// at its top row, a line off.
#[test]
fn a_block_under_the_cursor_keeps_its_place() {
    let mut state = TerminalState::new(80, 12, 100, ResolvedTheme::default());
    block(&mut state, None, "make", &[&long("a")], 1);
    block(&mut state, None, "pwd", &[&long("b")], 2);
    prompt(&mut state, None);
    run(&mut state, "make");
    state.feed(format!("{}\r\n{}\r\n", long("c"), long("d")).as_bytes());
    state.feed(b"\x1b[3;1H");
    for cols in [30, 80] {
        assert!(state.resize(cols, 12));
        let running = ("$ make".to_string(), None);
        let want = [mine("$ make", 1), mine("$ pwd", 2), running];
        assert_eq!(echoes(&state), want, "at {cols} columns");
    }
}

/// A program moves the cursor up past two finished blocks (to the
/// first block's output) and the width changes: every block keeps
/// its place and code, those under the cursor too. Wrong builds: an
/// unsigned count; the cursor's line found by the cursor.
#[test]
fn a_cursor_moved_up_past_blocks_moves_none() {
    let mut state = TerminalState::new(80, 14, 100, ResolvedTheme::default());
    block(&mut state, None, "make", &[&long("a")], 1);
    block(&mut state, None, "pwd", &[&long("b")], 2);
    block(&mut state, None, "ls", &[&long("c")], 3);
    prompt(&mut state, None);
    run(&mut state, "top");
    state.feed(b"\x1b[2;1H");
    for cols in [30, 80, 25] {
        assert!(state.resize(cols, 14));
        let running = ("$ top".to_string(), None);
        let want = [
            mine("$ make", 1),
            mine("$ pwd", 2),
            mine("$ ls", 3),
            running,
        ];
        assert_eq!(echoes(&state), want, "at {cols} columns");
    }
}

/// The debug line that says what a change of width lost.
fn losses(log: &[(Level, String)]) -> String {
    at(log, Level::Debug).join("\n")
}

/// Grok's G700 run: four columns, four rows, a finished `h` gone to
/// the scrollback, the cursor in column 0 of a wrapped continuation
/// (`abcd` / `efXY`) over a wrapped header (`1234` / `5678`), and a
/// wider screen that cuts the rows under the cursor. The block under
/// it is lost as cut there, nothing is logged at error, and `h`
/// keeps its place. Wrong build: no such outcome (the cut logged as
/// a wrong count).
#[test]
fn rows_cut_under_the_cursor_lose_their_block_quietly() {
    let mut state = TerminalState::new(4, 4, 10, ResolvedTheme::default());
    prompt(&mut state, None);
    run(&mut state, "h");
    state.feed(&d(1));
    state.feed(b"\r\nabcdefXY\r\n");
    state.feed(A);
    state.feed(b"12345678");
    state.feed(B);
    state.submitted("x");
    state.feed(C);
    state.feed(&d(7));
    state.feed(b"\x1b[2;1H");
    let (resized, log) = logged(|| state.resize(6, 4));
    assert!(resized);
    assert_eq!(at(&log, Level::Error), Vec::<&str>::new());
    assert!(losses(&log).contains("cut below the cursor 1,"), "{log:?}");
    assert_eq!(echoes(&state), [mine("$ h", 1)]);
}

/// Two finished `make`s under the cursor (a program moved it up to
/// `pwd`'s output), one header, other output; read, then the cursor
/// moved down by one block, so each count is one block off. Neither
/// code lands on the other's output. Wrong build: placement by the
/// header alone (A's code on B's rows).
#[test]
fn blocks_of_one_header_under_the_cursor_never_swap() {
    let mut state = TerminalState::new(80, 12, 100, ResolvedTheme::default());
    block(&mut state, None, "pwd", &["P"], 3);
    block(&mut state, None, "make", &["A"], 1);
    block(&mut state, None, "make", &["B"], 2);
    prompt(&mut state, None);
    run(&mut state, "top");
    state.feed(b"\x1b[2;1H");
    let read = state.capture_span_fingerprints();
    state.feed(b"\x1b[2B");
    assert!(state.resize(40, 12));
    state.reanchor_spans(read, FoundBy::Cursor);
    let own = [
        ("P".to_string(), Some(3)),
        ("A".to_string(), Some(1)),
        ("B".to_string(), Some(2)),
    ];
    let placed = outputs(&state);
    assert!(placed.iter().all(|block| own.contains(block)), "{placed:?}");
}

/// A prompt whose first line wraps at 20 columns; three blocks on 40
/// by 6 with a scrollback of 8. Narrowed to 20, the history is cut
/// back through `make`'s first line: its tail is the grid's top
/// line, and `make` is lost as cut there; `pwd` and `ls` keep their
/// echoes and codes, and nothing is logged at error. Wrong build: no
/// such outcome (the cut logged as a wrong count).
#[test]
fn a_wrapped_header_cut_at_the_top_loses_its_block_alone() {
    let first = format!("/{} (main)", "p".repeat(30));
    let mut state = TerminalState::new(40, 6, 8, ResolvedTheme::default());
    block(&mut state, Some(&first), "make", &["out 1"], 1);
    block(&mut state, Some(&first), "pwd", &["out 2"], 2);
    block(&mut state, Some(&first), "ls", &["out 3"], 3);
    prompt(&mut state, Some(&first));
    let (resized, log) = logged(|| state.resize(20, 6));
    assert!(resized);
    assert_eq!(at(&log, Level::Error), Vec::<&str>::new());
    assert!(losses(&log).contains("cut at the top 1,"), "{log:?}");
    assert_eq!(echoes(&state), [mine("$ pwd", 2), mine("$ ls", 3)]);
}

/// A running `cat` prints a line of three rows at 20 columns, more
/// lines under it, and moves the cursor to the screen's top row, the
/// line's second, text after it. A wider screen joins that row to
/// the first, in the scrollback, and cannot move the cursor there:
/// it leaves it on a blank row of its own, which splits the line.
/// Every block keeps its echo and code, the running one too. Wrong
/// builds: the cursor's line found by the cursor (every block a line
/// off); the running block hashed down to the cursor's line (lost).
#[test]
fn a_line_split_at_the_cursor_by_a_wider_screen_moves_no_block() {
    let mut state = TerminalState::new(20, 6, 100, ResolvedTheme::default());
    block(&mut state, None, "make", &["out 1"], 1);
    block(&mut state, None, "pwd", &["out 2"], 2);
    prompt(&mut state, None);
    run(&mut state, "cat");
    let ys = "y".repeat(50);
    state.feed(format!("first\r\n{ys}\r\nz1\r\nz2\r\nz3\r\nz4\x1b[1;11H").as_bytes());
    assert!(state.resize(80, 6));
    let running = ("$ cat".to_string(), None);
    assert_eq!(
        echoes(&state),
        [mine("$ make", 1), mine("$ pwd", 2), running]
    );
}

/// The rows and the width change together, more rows and fewer, on
/// a screen with no scrollback yet: alacritty adds or takes blank
/// rows under the cursor first, which no count of the width's change
/// can see. Every block keeps its echo and code. Wrong build: one
/// change, the blocks read before the rows move (every block lost).
#[test]
fn rows_and_width_changed_together_move_no_block() {
    for rows in [14, 7] {
        let mut state = TerminalState::new(80, 10, 100, ResolvedTheme::default());
        block(&mut state, None, "make", &[&long("a")], 1);
        block(&mut state, None, "pwd", &[&long("b")], 2);
        prompt(&mut state, None);
        assert!(state.resize(30, rows));
        let want = [mine("$ make", 1), mine("$ pwd", 2)];
        assert_eq!(echoes(&state), want, "to {rows} rows");
    }
}
