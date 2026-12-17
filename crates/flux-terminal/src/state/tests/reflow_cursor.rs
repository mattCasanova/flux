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
pub(super) fn outputs(state: &TerminalState) -> Vec<(String, Option<i32>)> {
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

/// The debug lines that say stray marks were taken off the grid.
fn marks_taken_off(log: &[(Level, String)]) -> Vec<&str> {
    at(log, Level::Debug)
        .into_iter()
        .filter(|line| line.starts_with("wrap marks taken off"))
        .collect()
}

/// After a change that kept every block: no stray mark was left but
/// the one counted, nothing is logged at error, and no loss is said.
fn one_mark_taken_off_and_nothing_lost(before: &[(Level, String)], log: &[(Level, String)]) {
    assert_eq!(marks_taken_off(before), Vec::<&str>::new());
    assert_eq!(
        marks_taken_off(log),
        ["wrap marks taken off cells short of their row's last: 1"]
    );
    assert_eq!(at(log, Level::Error), Vec::<&str>::new());
    assert!(
        !losses(log).contains("a change of width lost"),
        "{}",
        losses(log)
    );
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

/// A `cat` has ended, its output a line of three rows at 20 columns,
/// and the next program moves the cursor up onto that line's second
/// row, text after it. A wider screen splits the line at the cursor:
/// `cat`'s rows from there down are a line longer, and its end,
/// counted, would fall a line short of its own. It is lost, quietly,
/// as cut below the cursor (the running program under it too), and
/// `make` above keeps its place. Wrong build: an ended block hashed
/// down to the cursor's line only (`cat` placed, its last line given
/// to no block).
#[test]
fn an_ended_block_split_at_the_cursor_is_lost_whole() {
    let mut state = TerminalState::new(20, 6, 100, ResolvedTheme::default());
    block(&mut state, None, "make", &["out 1"], 1);
    let ys = "y".repeat(50);
    block(&mut state, None, "cat", &["first", &ys, "z1", "z2"], 2);
    prompt(&mut state, None);
    run(&mut state, "top");
    state.feed(b"\x1b[1;11H");
    let (resized, log) = logged(|| state.resize(80, 6));
    assert!(resized);
    assert_eq!(at(&log, Level::Error), Vec::<&str>::new());
    assert!(
        losses(&log).contains("cut below the cursor 2,"),
        "{}",
        losses(&log)
    );
    assert_eq!(echoes(&state), [mine("$ make", 1)]);
}

/// Fewer rows cut the row under a wrapped line a program moved the
/// cursor up onto, and the line keeps its wrap mark at the grid's
/// foot. A narrower screen leaves that mark on the line's last new
/// row, short of its last cell, where no reader of the grid looks;
/// alacritty's next narrowing joins there, and the prompt after it
/// runs on from the program's output: every count above is a line
/// off. Taken off first, every block keeps its echo and code, and
/// nothing is logged at error. Wrong build: the stray mark left on.
#[test]
fn a_wrap_mark_short_of_a_rows_end_joins_no_lines() {
    let mut state = TerminalState::new(30, 8, 100, ResolvedTheme::default());
    block(&mut state, None, "make", &["out 1"], 1);
    prompt(&mut state, None);
    run(&mut state, "prog");
    state.feed(format!("{}\r\n\x1b[4;1H", "x".repeat(50)).as_bytes());
    assert!(state.resize(30, 4));
    let (resized, before) = logged(|| state.resize(20, 4));
    assert!(resized);
    state.feed(b"\x1b[9B\r\n");
    state.feed(&d(5));
    block(&mut state, None, "pwd", &["out 2"], 2);
    prompt(&mut state, None);
    let (resized, log) = logged(|| state.resize(8, 4));
    assert!(resized);
    one_mark_taken_off_and_nothing_lost(&before, &log);
    let want = [mine("$ make", 1), mine("$ prog", 5), mine("$ pwd", 2)];
    assert_eq!(echoes(&state), want);
}

/// A wide character that does not fit at a row's end goes on to the
/// next row, and its row keeps a spacer there, marked as wrapping.
/// Fewer rows cut that next row away (a program moved the cursor up
/// onto the spacer's row), and a wider screen pulls the spacer, mark
/// and all, into the middle of the row above. alacritty's next
/// narrowing joins at such a spacer as at a stray wrap mark, and the
/// prompt after it runs on from the program's output. Taken off
/// first, every block keeps its echo and code, and nothing is logged
/// at error. Wrong build: only the wrap mark taken off.
#[test]
fn a_wide_characters_spacer_short_of_a_rows_end_joins_no_lines() {
    let mut state = TerminalState::new(14, 8, 100, ResolvedTheme::default());
    block(&mut state, None, "make", &["out 1"], 1);
    prompt(&mut state, None);
    run(&mut state, "prog");
    let line = format!("{}{}漢c", "a".repeat(14), "b".repeat(13));
    state.feed(format!("{line}\r\n\x1b[2A").as_bytes());
    let rows = usize::try_from(state.term.grid().cursor.point.line.0 + 1).expect("on the screen");
    assert!(state.resize(14, rows));
    let (resized, before) = logged(|| state.resize(120, rows));
    assert!(resized);
    state.feed(b"\x1b[9B\r\n");
    state.feed(&d(5));
    block(&mut state, None, "pwd", &["out 2"], 2);
    prompt(&mut state, None);
    let (resized, log) = logged(|| state.resize(14, rows));
    assert!(resized);
    one_mark_taken_off_and_nothing_lost(&before, &log);
    let want = [mine("$ make", 1), mine("$ prog", 5), mine("$ pwd", 2)];
    assert_eq!(echoes(&state), want);
}

/// The lines under the cursor that a wider screen moves (41 of 1123
/// in the measurement, scratch `zz_anchor.log`): `cat` has ended, its
/// output a line of three rows at 20 columns, `pwd` has ended under
/// it, and the next program moves the cursor up onto that line's
/// second row, text after it. The wider screen splits the line at the
/// cursor, so each line under it is a line further down than its
/// count says. `cat`, `pwd` and the running block are lost as cut
/// below the cursor, none placed a line off, nothing is logged at
/// error, and `make` above keeps its place. Wrong build: no cut below
/// the cursor (the counts under it taken as wrong).
#[test]
fn blocks_under_a_line_split_by_a_wider_screen_are_lost_not_moved() {
    let mut state = TerminalState::new(20, 7, 100, ResolvedTheme::default());
    block(&mut state, None, "make", &["out 1"], 1);
    let ys = "y".repeat(50);
    block(&mut state, None, "cat", &["first", &ys, "z1"], 2);
    block(&mut state, None, "pwd", &["out 3"], 3);
    prompt(&mut state, None);
    run(&mut state, "top");
    state.feed(b"\x1b[1;11H");
    assert_eq!(
        state.row_text(0),
        "y".repeat(20),
        "the cursor on the line's second row"
    );
    let (resized, log) = logged(|| state.resize(80, 7));
    assert!(resized);
    assert_eq!(at(&log, Level::Error), Vec::<&str>::new());
    assert!(
        losses(&log).contains("cut below the cursor 3,"),
        "{}",
        losses(&log)
    );
    assert_eq!(echoes(&state), [mine("$ make", 1)]);
}

/// A running command's echo wraps over three rows at 20 columns, and
/// the program moves the cursor up onto the echo's second row, the
/// screen's top, text after it. A wider screen splits the line at the
/// cursor: the block starts on the cursor's line and no longer reads
/// there as it did. It is lost as cut below the cursor, not as a
/// wrong count, and `make` above keeps its place. Wrong build: a block
/// counted to the cursor's line not taken as cut there (an error
/// logged).
#[test]
fn a_block_whose_first_line_the_cursor_splits_is_cut_quietly() {
    let mut state = TerminalState::new(20, 6, 100, ResolvedTheme::default());
    block(&mut state, None, "make", &["out 1"], 1);
    prompt(&mut state, None);
    run(&mut state, &"c".repeat(49));
    state.feed(b"o0\r\no1\r\no2\r\n\x1b[1;11H");
    assert_eq!(
        state.row_text(0),
        "c".repeat(20),
        "the cursor on the echo's second row"
    );
    let (resized, log) = logged(|| state.resize(80, 6));
    assert!(resized);
    assert_eq!(at(&log, Level::Error), Vec::<&str>::new());
    assert!(
        losses(&log).contains("cut below the cursor 1,"),
        "{}",
        losses(&log)
    );
    assert_eq!(echoes(&state), [mine("$ make", 1)]);
}
