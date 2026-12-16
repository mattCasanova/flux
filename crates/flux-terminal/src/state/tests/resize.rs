//! Resizing: what a new height or width does to the blocks, on the
//! main screen and under a full-screen program.

use super::*;

#[test]
fn row_resize_keeps_span_rows_column_resize_drops_them() {
    let mut state = TerminalState::new(80, 24, 1000, ResolvedTheme::default());
    for i in 0..40 {
        state.process_bytes(format!("filler {i}\r\n").as_bytes());
    }
    cycle(&mut state, "P> ", "cmd", &["out"], 0);
    let span = state.tracker().spans().next().copied().unwrap();

    // Grow rows: lines are pulled from history onto the screen.
    state.resize(80, 30);
    let history = state.term.grid().history_size();
    let line = state.tracker().line(history, span.prompt_start);
    assert_eq!(
        state.row_text(num::i32_from_i64(line)),
        "P> cmd",
        "after growing rows"
    );
    assert_eq!(state.row_text(num::i32_from_i64(line) + 1), "out");

    // Shrink rows: lines are pushed into history.
    state.resize(80, 12);
    let history = state.term.grid().history_size();
    let line = state.tracker().line(history, span.prompt_start);
    assert_eq!(
        state.row_text(num::i32_from_i64(line)),
        "P> cmd",
        "after shrinking rows"
    );

    // Column change reflows: blocks survive via content
    // re-anchoring (pain #27) — the closed span is re-located.
    state.resize(60, 12);
    let survivors: Vec<Span> = state.tracker().spans().copied().collect();
    assert_eq!(
        survivors.len(),
        1,
        "block survived the reflow: {survivors:?}"
    );
    let span = survivors[0];
    assert!(span.is_closed());
    assert!(
        state
            .debug_row_text_abs(span.prompt_start)
            .starts_with("P> cmd")
    );
    assert_eq!(state.debug_row_text_abs(span.output_start.unwrap()), "out");
    cycle(&mut state, "P> ", "again", &["y"], 0);
    assert_eq!(state.tracker().spans().count(), 2);
}

/// The pain-#27 scenario: a split halves the width; blocks
/// (including one whose output line re-wraps and the selection
/// highlight) must survive.
#[test]
fn blocks_survive_column_reflow_with_rewrapping_and_selection() {
    let mut state = TerminalState::new(80, 24, 1000, ResolvedTheme::default());
    let long = "x".repeat(70); // one row at 80 cols, two rows at 40
    cycle(&mut state, "~ >", "echo long", &[&long], 0);
    cycle(&mut state, "~ >", "true", &[], 1);
    state.process_bytes(A);
    state.process_bytes(b"~ >");
    state.process_bytes(B);
    // Select the first block, then split (width 80 → 40).
    assert!(state.select_block_step(-1));
    assert!(state.select_block_step(-1));
    let before = state.selected_block_text().unwrap();
    assert!(before.starts_with("~ >echo long"), "{before:?}");

    state.resize(40, 24);

    let spans: Vec<Span> = state.tracker().spans().copied().collect();
    let closed: Vec<&Span> = spans.iter().filter(|s| s.is_closed()).collect();
    assert_eq!(closed.len(), 2, "both blocks survived: {spans:?}");
    // First block: header re-anchored, output now wraps two rows,
    // extent still ends before the second block.
    let first = closed[0];
    assert!(
        state
            .debug_row_text_abs(first.prompt_start)
            .starts_with("~ >echo long")
    );
    // Block selection followed the block across the reflow.
    let text = state.selected_block_text().expect("selection survived");
    assert!(text.starts_with("~ >echo long"), "{text:?}");
    assert!(
        text.contains(&long),
        "full wrapped output present: {text:?}"
    );
    assert!(!text.contains("true"), "does not bleed into the next block");
    // Second block: exit code + duration preserved.
    let second = closed[1];
    assert_eq!(second.exit_code, Some(1));
    assert!(second.duration.is_some());
    assert!(
        state
            .debug_row_text_abs(second.prompt_start)
            .starts_with("~ >true")
    );

    // New commands keep working after the reflow.
    cycle(&mut state, "~ >", "after", &["z"], 0);
    assert_eq!(state.tracker().spans().filter(|s| s.is_closed()).count(), 3);
}

/// Two identical commands re-anchor to their own rows (sequential
/// matching), not both to the first occurrence.
#[test]
fn duplicate_commands_reanchor_in_order() {
    let mut state = TerminalState::new(80, 24, 1000, ResolvedTheme::default());
    cycle(&mut state, "~ >", "ls", &["one"], 0);
    cycle(&mut state, "~ >", "ls", &["two"], 0);
    state.process_bytes(A);
    state.process_bytes(b"~ >");
    state.process_bytes(B);
    state.resize(60, 24);
    let closed: Vec<Span> = state
        .tracker()
        .spans()
        .filter(|s| s.is_closed())
        .copied()
        .collect();
    assert_eq!(closed.len(), 2);
    assert_ne!(closed[0].prompt_start, closed[1].prompt_start);
    assert_eq!(
        state.debug_row_text_abs(closed[0].output_start.unwrap()),
        "one"
    );
    assert_eq!(
        state.debug_row_text_abs(closed[1].output_start.unwrap()),
        "two"
    );
}

/// Blocks are numbered against the main screen's scrollback. While a
/// full-screen program is up the grid in front is its own, with
/// none: a change of width there, or a read of a block's text, must
/// not ask that grid for the blocks' rows. And the blocks are still
/// there, on the right rows, when the program leaves.
#[test]
fn blocks_outlive_a_width_change_under_a_full_screen_program() {
    let block = |state: &mut TerminalState, command: &str, lines: usize| {
        state.process_bytes(
            format!("\x1b]133;A\x07$ \x1b]133;B\x07{command}\r\n\x1b]133;C\x07").as_bytes(),
        );
        for i in 0..lines {
            state.process_bytes(format!("{command} line {i}\r\n").as_bytes());
        }
        state.process_bytes(b"\x1b]133;D;0\x07");
    };
    let headers = |state: &TerminalState| {
        let history = state.term.grid().history_size();
        state
            .tracker
            .spans()
            .map(|span| {
                let line = state.tracker.line(history, span.prompt_start);
                state.logical_line_text(line)
            })
            .collect::<Vec<_>>()
    };
    let mut state = TerminalState::new(80, 24, 1000, ResolvedTheme::default());
    for (i, lines) in [3, 40, 2, 60, 5, 1].into_iter().enumerate() {
        block(&mut state, &format!("cmd{i}"), lines);
    }
    state.process_bytes(b"\x1b]133;A\x07$ \x1b]133;B\x07vim\r\n\x1b]133;C\x07");
    let before = headers(&state);
    assert_eq!(before.len(), 7);
    assert!(before.first().is_some_and(|text| text.contains("cmd0")));
    assert!(state.select_block_step(-1));

    // Among other modes, as programs send it.
    state.process_bytes(b"\x1b[?1049;2004h");
    assert!(state.is_alt_screen());
    drop(state.selected_block_text());
    drop(state.last_block_output());
    state.resize(60, 24);
    drop(state.grid_snapshot());
    drop(state.selected_block_text());
    state.resize(47, 20);
    drop(state.grid_snapshot());

    state.process_bytes(b"\x1b[?1049l");
    assert_eq!(headers(&state), before, "each block, on its own header");
    drop(state.grid_snapshot());
    state.resize(100, 30);
    assert_eq!(headers(&state), before);

    // A program that takes the screen and gives it back with no
    // change of width leaves the blocks as they were.
    state.process_bytes(b"\x1b[?1049h");
    state.resize(100, 28);
    state.process_bytes(b"\x1b[?1049l");
    assert_eq!(headers(&state), before);
}

/// A terminal with no columns or no rows is not a size: it is
/// refused, and the terminal stays as it was.
#[test]
fn a_size_of_nothing_is_refused() {
    let mut state = TerminalState::new(20, 4, 100, ResolvedTheme::default());
    state.process_bytes(b"one\r\n");
    state.resize(0, 4);
    state.resize(20, 0);
    state.resize(0, 0);
    assert_eq!((state.cols(), state.rows()), (20, 4));
    state.resize(10, 3);
    assert_eq!((state.cols(), state.rows()), (10, 3));
}
