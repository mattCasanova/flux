//! Wrapped rows read as one line, and blocks carried through a
//! change of width by what they look like.

use log::Level;

use super::*;
use crate::test_log::{at, logged};

/// A 10-column, 6-row screen: `ab` on line 0, 25 letters wrapped
/// over lines 1 to 3, `end` on line 4.
fn wrapped() -> TerminalState {
    let mut state = TerminalState::new(10, 6, 100, ResolvedTheme::default());
    state.feed(b"ab\r\nABCDEFGHIJKLMNOPQRSTUVWXY\r\nend");
    state
}

/// A wrapped line is read as one, from whichever of its rows the
/// reading starts on, and ends after its last row.
#[test]
fn a_wrapped_line_is_one_line_from_its_first_row_to_its_last() {
    let state = wrapped();
    // (line, the text from it on, the line after its end)
    let cases = [
        (0, "ab", 1),
        (1, "ABCDEFGHIJKLMNOPQRSTUVWXY", 4),
        (2, "KLMNOPQRSTUVWXY", 4),
        (3, "UVWXY", 4),
        (4, "end", 5),
        (5, "", 6),
    ];
    for (line, text, end) in cases {
        assert_eq!(
            (state.logical_line_text(line), state.logical_line_end(line)),
            (text.to_string(), end),
            "from line {line}"
        );
    }
    assert_eq!(state.count_logical_lines(0, 6), 4);
}

/// A wrapped row can end up as the last row of the screen (here by
/// scrolling the screen down), its other half gone. The line is
/// then what is left of it and ends with the screen: no row under
/// the screen is asked for.
#[test]
fn a_wrapped_row_at_the_foot_of_the_screen_ends_its_line_there() {
    let mut state = wrapped();
    state.feed(b"\x1b[3T");
    assert!(state.row_wraps(5), "the row that wraps is the last one");
    let (read, log) = logged(|| (state.logical_line_text(5), state.logical_line_end(5)));
    assert_eq!(read, ("KLMNOPQRST".to_string(), 6));
    assert_eq!(at(&log, Level::Error), Vec::<&str>::new());
}

fn spans_of(state: &TerminalState) -> Vec<Span> {
    state.tracker().spans().copied().collect()
}

/// The place where a prompt ends is carried through a reflow as a
/// count of characters into the prompt's line: after a change of
/// width it is on the row and column that character moved to.
#[test]
fn the_end_of_a_wrapped_prompt_follows_its_character_through_a_reflow() {
    let mut state = TerminalState::new(80, 24, 1000, ResolvedTheme::default());
    state.feed(b"one\r\ntwo\r\n");
    let prompt = "p".repeat(90);
    cycle(&mut state, &prompt, "cmd", &["out"], 0);
    let start = spans_of(&state)[0].prompt_start;
    assert_eq!((start, spans_of(&state)[0].prompt_end), (2, Some((3, 10))));

    // (new width, the row and column of the 91st character)
    for (cols, row, col) in [(60, 1, 30), (30, 3, 0), (45, 2, 0), (100, 0, 90)] {
        state.resize(cols, 24);
        let span = spans_of(&state)[0];
        assert_eq!(
            (span.prompt_start, span.prompt_end, span.output_start),
            (2, Some((2 + row, col)), Some(2 + row + 1)),
            "at {cols} columns"
        );
    }
}

/// A prompt that ends on the last row of the screen still ends
/// there, on the screen, after a change of width.
#[test]
fn a_prompt_end_on_the_last_row_stays_on_the_screen_through_a_reflow() {
    let mut state = TerminalState::new(80, 6, 100, ResolvedTheme::default());
    state.feed(b"1\r\n2\r\n3\r\n4\r\n");
    state.feed(A);
    state.feed(b"top\r\n$ ");
    state.feed(B);
    state.feed(b"cmd");
    state.feed(C);
    assert_eq!(spans_of(&state)[0].prompt_end, Some((5, 2)));
    state.resize(20, 6);
    let span = spans_of(&state)[0];
    assert_eq!((span.prompt_start, span.prompt_end), (4, Some((5, 2))));
}

/// A block whose first row is nowhere to be found after a reflow is
/// dropped, with its selection, and that is no error: it has gone
/// out of the scrollback.
#[test]
fn a_block_not_found_after_a_reflow_is_dropped_quietly() {
    let mut state = TerminalState::new(80, 24, 1000, ResolvedTheme::default());
    cycle(&mut state, "$ ", "gone", &["out"], 0);
    assert!(state.select_block_step(-1));
    let (blocks, log) = logged(|| state.capture_span_fingerprints());
    assert_eq!((blocks.len(), at(&log, Level::Error).len()), (1, 0));
    state.feed(b"\x1b[H\x1b[2J\x1b[3J");
    let ((), log) = logged(|| state.reanchor_spans(blocks));
    assert_eq!(at(&log, Level::Error), Vec::<&str>::new());
    assert_eq!((spans_of(&state), state.selected_block), (vec![], None));
}

/// A block said to start under the screen has no row to be read
/// from: it is left out, and the log says how many were.
#[test]
fn blocks_that_start_below_the_screen_are_left_out_aloud() {
    let mut state = TerminalState::new(80, 24, 1000, ResolvedTheme::default());
    cycle(&mut state, "$ ", "real", &["out"], 0);
    let real = spans_of(&state)[0];
    let below = |row| Span {
        prompt_start: row,
        output_start: Some(row + 1),
        ..real
    };
    state
        .tracker
        .replace_spans(vec![real, below(24), below(30)]);
    let (blocks, log) = logged(|| state.capture_span_fingerprints());
    let said = at(&log, Level::Error);
    assert_eq!((blocks.len(), said.len()), (1, 1), "{said:?}");
    assert!(
        said.iter()
            .all(|line| line.starts_with("2 blocks start below the screen's 24 rows")),
        "{said:?}"
    );
}
