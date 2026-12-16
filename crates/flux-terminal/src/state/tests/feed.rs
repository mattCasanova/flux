//! Feeding output in: where a run of bytes ends, what a full-screen
//! program's coming and going does to the blocks, and the history
//! kept to its size.

use log::Level;

use super::*;
use crate::state::feed::run_end;
use crate::test_log::{at, logged};

/// A run ends just after a byte that can end an OSC, the first byte
/// of the run included, and just before one that starts a sequence,
/// unless that byte is the run's first.
#[test]
fn a_run_ends_after_a_terminator_and_before_an_introducer() {
    // (bytes, start, end)
    let cases: &[(&[u8], usize, usize)] = &[
        (b"\x07ab", 0, 1),
        (b"\\ab", 0, 1),
        (b"a\x9cb", 1, 2),
        (b"ab\x07cd", 0, 3),
        (b"ab\x1b]cd", 0, 2),
        (b"\x1b]0;t\x07x", 0, 6),
        (b"\x1b\x1bx", 0, 1),
        (b"abc", 1, 3),
        (b"abc", 3, 3),
    ];
    for &(bytes, start, end) in cases {
        assert_eq!(run_end(bytes, start), end, "{bytes:?} from {start}");
    }
}

/// A terminal with a finished `ls`, and `vim` just started.
fn with_vim_started() -> TerminalState {
    let mut state = TerminalState::new(80, 24, 1000, ResolvedTheme::default());
    cycle(&mut state, "$ ", "ls", &["a"], 0);
    state.feed(A);
    state.feed(b"$ ");
    state.feed(B);
    state.feed(b"vim\r\n");
    state.feed(C);
    state
}

/// A program's request for the screen that came whole lets the
/// blocks be found again after a change of width under it. One cut
/// in two by a read left nothing to find them by: they are dropped,
/// and the log says so.
#[test]
fn blocks_not_read_before_a_width_change_under_a_program_are_dropped_aloud() {
    // (the request as read, warnings, blocks left)
    let cases: &[(&[&[u8]], usize, usize)] =
        &[(&[b"\x1b[?1049h"], 0, 2), (&[b"\x1b[?10", b"49h"], 1, 0)];
    for &(reads, warnings, blocks) in cases {
        let mut state = with_vim_started();
        for read in reads {
            state.feed(read);
        }
        assert!(state.is_alt_screen());
        state.resize(40, 24);
        let ((), log) = logged(|| state.feed(b"\x1b[?1049l"));
        let said = at(&log, Level::Warn);
        assert_eq!(
            (said.len(), state.tracker().spans().count()),
            (warnings, blocks),
            "{reads:?}: {said:?}"
        );
        assert!(
            said.iter()
                .all(|line| line.contains("earlier blocks are no longer marked")),
            "{said:?}"
        );
    }
}

/// The text on a block's first row and on its first row of output.
fn first_rows(state: &TerminalState) -> Vec<(String, Option<String>)> {
    state
        .tracker()
        .spans()
        .map(|span| {
            (
                state.debug_row_text_abs(span.prompt_start),
                span.output_start.map(|row| state.debug_row_text_abs(row)),
            )
        })
        .collect()
}

/// A width change under a full-screen program rewraps the main
/// screen behind it. When the program leaves, each block is on the
/// rows its text moved to.
#[test]
fn blocks_are_on_their_new_rows_after_a_width_change_under_a_program() {
    let mut state = TerminalState::new(80, 24, 1000, ResolvedTheme::default());
    let long = "x".repeat(150);
    cycle(&mut state, "$ ", "long", &[&long], 0);
    cycle(&mut state, "$ ", "after", &["y"], 3);
    state.feed(A);
    state.feed(b"$ ");
    state.feed(B);
    state.feed(b"vim\r\n");
    state.feed(C);
    state.feed(b"\x1b[?1049h");
    state.resize(40, 24);
    state.feed(b"\x1b[?1049l");

    let text = |header: &str, output: &str| (header.to_string(), Some(output.to_string()));
    assert_eq!(
        first_rows(&state),
        [
            text("$ long", &"x".repeat(40)),
            text("$ after", "y"),
            text("$ vim", ""),
        ]
    );
    let codes: Vec<Option<i32>> = state.tracker().spans().map(|s| s.exit_code).collect();
    assert_eq!(codes, [Some(0), Some(3), None]);
}

/// With no scrollback every row that leaves the screen is gone at
/// once, and counted: the blocks stay on their own rows, and nothing
/// is said to have been lost.
#[test]
fn with_no_scrollback_the_rows_that_leave_are_still_counted() {
    let mut state = TerminalState::new(80, 24, 0, ResolvedTheme::default());
    let ((), log) = logged(|| {
        for i in 0..30 {
            state.feed(format!("filler {i}\r\n").as_bytes());
        }
        cycle(&mut state, "$ ", "cmd", &["out"], 0);
        for i in 0..5 {
            state.feed(format!("more {i}\r\n").as_bytes());
        }
    });
    assert_eq!(at(&log, Level::Warn), Vec::<&str>::new());
    // 38 rows went by a 24-row screen.
    assert_eq!(
        (state.term.grid().history_size(), state.tracker().dropped()),
        (0, 14)
    );
    let text = ("$ cmd".to_string(), Some("out".to_string()));
    assert_eq!(first_rows(&state), [text]);
}

/// More rows pushed off in one step than the history has room to
/// count: the blocks' rows can no longer be trusted, so the blocks
/// are dropped, and the log says so.
#[test]
fn a_step_that_overruns_the_history_drops_the_blocks_aloud() {
    let mut state = TerminalState::new(80, 24, 10, ResolvedTheme::default());
    cycle(&mut state, "$ ", "cmd", &["out"], 0);
    // Each of these pushes a screen of rows off the top.
    let ((), log) = logged(|| state.feed(&b"\x1b[24S".repeat(80)));
    let said = at(&log, Level::Warn);
    assert_eq!(
        (said.len(), state.tracker().spans().count()),
        (1, 0),
        "{said:?}"
    );
    assert!(said.iter().all(|line| line.contains("history ceiling hit")));
    assert_eq!(state.term.grid().history_size(), 10);
}
