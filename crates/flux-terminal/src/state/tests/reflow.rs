//! Wrapped rows read as one line, and blocks carried through a
//! change of width by what they look like.

use log::Level;

use super::*;
use crate::state::reflow::FoundBy;
use flux_testlog::{at, logged};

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

/// Asked for more lines than the screen holds from where it starts,
/// the reading gives those it holds, and asks for no row under the
/// screen. Wrong build: an empty line read from under the screen, and
/// an error logged for it.
#[test]
fn lines_are_read_to_the_foot_of_the_screen_and_no_further() {
    let state = wrapped();
    let (lines, log) = logged(|| state.logical_lines(4, 5));
    assert_eq!(lines, ["end", ""]);
    assert_eq!(at(&log, Level::Error), Vec::<&str>::new());
}

/// A place counted in cells along a line is found row by row, and
/// never under the screen: past a last row that wraps (its other
/// half scrolled away) it is on that row, just past its last
/// column, and no row under the screen is asked for.
#[test]
fn a_place_along_a_line_is_never_under_the_screen() {
    let mut state = wrapped();
    // (the line's first row, cells along it, the row and column)
    for (line, cells, place) in [
        (1, 0, (1, 0)),
        (1, 9, (1, 9)),
        (1, 10, (2, 0)),
        (1, 24, (3, 4)),
    ] {
        assert_eq!(state.place_in_line(line, cells), place, "{cells} cells");
    }
    // Past the line's end: on its last row.
    assert_eq!(state.place_in_line(1, 37), (3, 10));
    state.feed(b"\x1b[3T");
    let (place, log) = logged(|| state.place_in_line(5, 25));
    assert_eq!(place, (5, 10));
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

/// A prompt can end to the right of everything on its row (the
/// cursor was moved there, and nothing written). Counted in
/// characters, that place is rows further down once the screen is
/// narrower, and the row has not grown: on the last row it would be
/// under the screen. It is kept on its row, just past the last
/// column.
#[test]
fn a_prompt_end_past_its_rows_text_on_the_last_row_stays_on_the_screen() {
    let mut state = TerminalState::new(80, 6, 100, ResolvedTheme::default());
    state.feed(b"1\r\n2\r\n3\r\n4\r\n");
    state.feed(A);
    state.feed(b"top\r\n$\x1b[60C");
    state.feed(B);
    // The cursor goes back to the row's start: left where it was,
    // the row would be kept as long as the cursor is far along it.
    state.feed(b"\r");
    state.feed(C);
    assert_eq!(spans_of(&state)[0].prompt_end, Some((5, 61)));
    state.resize(20, 6);
    let span = spans_of(&state)[0];
    assert_eq!((span.prompt_start, span.prompt_end), (4, Some((5, 20))));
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
    assert_eq!((blocks.blocks.len(), at(&log, Level::Error).len()), (1, 0));
    // Out of the scrollback, as a full one drops its oldest lines.
    state.feed(b"\x1b[H\x1b[2J");
    state.term.grid_mut().clear_history();
    let ((), log) = logged(|| state.reanchor_spans(blocks, FoundBy::Cursor));
    assert_eq!(at(&log, Level::Error), Vec::<&str>::new());
    assert_eq!((spans_of(&state), state.selected_block), (vec![], None));
}

/// Fewer rows, made first in a change of width too, cut the rows
/// under a cursor a program moved up: the blocks that started there
/// have nothing left to carry. They are lost past the grid, quietly;
/// those above are placed. Wrong build: the cut blocks logged at
/// error, as a state that should not come.
#[test]
fn blocks_cut_with_the_rows_under_the_cursor_are_left_out_quietly() {
    let mut state = TerminalState::new(80, 24, 1000, ResolvedTheme::default());
    for (code, command) in (0..).zip(["one", "two", "three", "four"]) {
        cycle(&mut state, "$ ", command, &["out"], code);
    }
    state.feed(&[A, b"$ ", B, b"prog\r\n", C, b"\x1b[3;1H"].concat());
    let (resized, log) = logged(|| state.resize(40, 4));
    assert!(resized);
    assert_eq!(at(&log, Level::Error), Vec::<&str>::new());
    let said = at(&log, Level::Debug);
    assert!(
        said.iter()
            .any(|line| line.contains("lost 3 blocks: past the grid 3,")),
        "{said:?}"
    );
    let codes: Vec<_> = spans_of(&state)
        .iter()
        .map(|span| (span.prompt_start, span.exit_code))
        .collect();
    assert_eq!(codes, [(0, Some(0)), (2, Some(1))]);
}

/// A prompt of two lines with a hard newline between them: the first
/// line does not grow or shrink with the width, so the prompt's end
/// stays on the row its own line starts on, at its own column.
#[test]
fn the_end_of_a_two_line_prompt_stays_on_its_own_line_through_a_reflow() {
    let mut state = TerminalState::new(80, 24, 1000, ResolvedTheme::default());
    state.feed(b"one\r\n");
    cycle(&mut state, "~/src/flux main\r\n$ ", "cmd", &["out"], 0);
    assert_eq!(
        (
            spans_of(&state)[0].prompt_start,
            spans_of(&state)[0].prompt_end
        ),
        (1, Some((2, 2)))
    );
    for cols in [30, 50, 7, 120] {
        state.resize(cols, 24);
        let span = spans_of(&state)[0];
        // The first line is 15 characters: over 7 columns it takes
        // three rows, and one at every other width here.
        let first = if cols == 7 { 3 } else { 1 };
        assert_eq!(
            (span.prompt_start, span.prompt_end, span.output_start),
            (1, Some((1 + first, 2)), Some(1 + first + 1)),
            "at {cols} columns"
        );
    }
}

/// The same when the prompt's second line is itself wrapped: the end
/// is counted in characters from where that line starts.
#[test]
fn the_end_of_a_two_line_prompt_whose_second_line_wraps_follows_its_character() {
    let mut state = TerminalState::new(20, 24, 1000, ResolvedTheme::default());
    let second = "p".repeat(25);
    cycle(&mut state, &format!("top\r\n{second}"), "cmd", &["out"], 0);
    assert_eq!(spans_of(&state)[0].prompt_end, Some((2, 5)));
    // (new width, the row and column of the 26th character of the
    // second line)
    for (cols, row, col) in [(10, 3, 5), (25, 2, 0), (40, 1, 25), (20, 2, 5)] {
        state.resize(cols, 24);
        let span = spans_of(&state)[0];
        assert_eq!(
            (span.prompt_start, span.prompt_end),
            (0, Some((row, col))),
            "at {cols} columns"
        );
    }
}

/// Where the first `@` on the screen or in the scrollback is: the
/// first character of the command echoed by the tests below.
fn echo_cell(state: &TerminalState) -> Option<(AbsRow, usize)> {
    let history = state.term.grid().history_size();
    let top = -num::i32_from_usize(history);
    (top..num::i32_from_usize(state.rows)).find_map(|line| {
        let col = state.row_text(line).chars().position(|c| c == '@')?;
        Some((state.tracker().abs(history, line), col))
    })
}

/// A prompt whose last line fills its row to the last column ends
/// past that column: the command starts on the next row. Through a
/// change of width its end stays on the command's first character,
/// and the command is read without the prompt's last character.
#[test]
fn a_prompt_that_fills_its_row_ends_past_the_last_column() {
    let mut state = TerminalState::new(20, 24, 1000, ResolvedTheme::default());
    cycle(
        &mut state,
        "P7723xjicu/ef>~c\r\n/km-bvxrdm>~kydrci$>",
        "@md",
        &["out"],
        0,
    );
    assert_eq!(spans_of(&state)[0].prompt_end, Some((1, 20)));
    assert_eq!(state.last_command().unwrap().text, "@md");
    for cols in [22, 10, 20, 40] {
        state.resize(cols, 24);
        let end = spans_of(&state)[0].prompt_end.unwrap();
        // On the echo, or just past the row the prompt fills again.
        let filled = (echo_cell(&state).unwrap().0 - 1, cols);
        let echo = echo_cell(&state).unwrap();
        assert!(
            [echo, filled].contains(&end),
            "at {cols} columns: {end:?}, the echo at {echo:?}"
        );
    }
}

/// A wide character that does not fit the end of a row leaves a
/// cell empty there and goes to the next row. That cell is no
/// character: at a width where the character fits, it is not there,
/// and the prompt's end is still on the command. (On the prompt's
/// second line: a block whose first line has such a cell is not
/// found again after a reflow at all, which is another fault.)
#[test]
fn the_cell_a_wide_character_leaves_empty_is_not_counted_through_a_reflow() {
    let mut state = TerminalState::new(23, 24, 1000, ResolvedTheme::default());
    let prompt = format!("top\r\n{}\u{754c}bc$ ", "a".repeat(22));
    cycle(&mut state, &prompt, "@md", &["out"], 0);
    assert_eq!(spans_of(&state)[0].prompt_end, Some((2, 6)));
    // (new width, the row and column of the `@`)
    for (cols, row, col) in [(29, 1, 28), (23, 2, 6), (12, 3, 4), (25, 2, 3)] {
        state.resize(cols, 24);
        assert_eq!(echo_cell(&state), Some((row, col)), "at {cols} columns");
        assert_eq!(
            spans_of(&state)[0].prompt_end,
            Some((row, col)),
            "at {cols} columns"
        );
    }
}

/// Grok's G5: the cursor's line counted above the grid (more lines
/// under it when read than the grid holds now), and blocks on the
/// grid that do not read there as they did: the count is wrong, and
/// each is said at error as a mismatch, not passed over as cut below
/// the cursor. The read is made by hand and the rows then cut, as no
/// change of width leaves such a count. Wrong build: every on-grid
/// line taken as under the cursor's.
#[test]
fn a_wrong_count_under_a_cursor_line_above_the_grid_is_a_mismatch() {
    let mut state = TerminalState::new(80, 20, 0, ResolvedTheme::default());
    for (code, cmd) in ["a", "b", "c", "d", "e", "f", "g", "h"].iter().enumerate() {
        cycle(
            &mut state,
            "$ ",
            cmd,
            &[&format!("{cmd} out")],
            i32::try_from(code).unwrap(),
        );
    }
    state.feed(b"\x1b[1;1H");
    let read = state.capture_span_fingerprints();
    assert!(state.resize(80, 10));
    let ((), log) = logged(|| state.reanchor_spans(read, FoundBy::Bottom));
    let wrong = at(&log, Level::Error)
        .iter()
        .filter(|line| line.contains("the count is wrong"))
        .count();
    assert_eq!(wrong, 2, "{log:?}");
    assert!(
        at(&log, Level::Debug)
            .iter()
            .any(|line| line.contains("cut below the cursor 0, mismatch 2")),
        "{log:?}"
    );
}

/// Output that starts on its prompt's line (a program run from the
/// line editor, no newline before it), and a block that ends on that
/// line too: each part is read as the one line it starts on, and that
/// is said. Wrong build: a count of no lines made one with no word.
#[test]
fn a_part_that_ends_where_it_starts_is_read_as_one_line_and_said() {
    let mut state = TerminalState::new(20, 6, 100, ResolvedTheme::default());
    state.feed(&[A, b"$ ", B, b"x", C, &d(0)].concat());
    state.feed(b"\r\n");
    let (resized, log) = logged(|| state.resize(30, 6));
    assert!(resized);
    let said = at(&log, Level::Debug)
        .into_iter()
        .filter(|line| line.contains("ends where it starts"))
        .count();
    assert_eq!(said, 2, "{log:?}");
}

/// At a new width a block's output starts on the row after its
/// header, wrapped or not: the header is put back as as many lines as
/// it was read as. Wrong build: a line more read, so the output
/// started a line late, its first line taken into the header.
#[test]
fn the_output_starts_under_the_header_at_a_new_width() {
    let mut state = TerminalState::new(40, 12, 100, ResolvedTheme::default());
    cycle(&mut state, "$ ", "echo hi", &["hi", "there"], 0);
    state.feed(A);
    state.feed(b"$ ");
    state.feed(B);
    for cols in [20, 6, 40] {
        assert!(state.resize(cols, 12));
        let first = state.debug_spans()[0];
        let header_rows = "$ echo hi".len().div_ceil(cols);
        let header_end = first.prompt_start + i64::try_from(header_rows).unwrap();
        assert_eq!(first.output_start, Some(header_end), "at {cols} columns");
    }
}
