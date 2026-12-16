//! What is in view: the live prompt hidden, the screen after a
//! clear, and the stream left plain when blocks are off.

use super::*;

#[test]
fn live_prompt_is_pulled_off_the_bottom_when_screen_is_full() {
    let mut state = TerminalState::new(80, 24, 1000, ResolvedTheme::default());
    for i in 0..40 {
        state.process_bytes(format!("line {i}\r\n").as_bytes());
    }
    // Prompt lands on the bottom row (23).
    state.process_bytes(A);
    state.process_bytes(b"~ \xe2\x9d\xaf ");
    state.process_bytes(B);
    assert_eq!(
        state.tracker().live_prompt(),
        Some((
            {
                let h = state.term.grid().history_size();
                state.tracker().abs(h, 23)
            },
            {
                let h = state.term.grid().history_size();
                state.tracker().abs(h, 23)
            }
        ))
    );

    let grid = state.grid_snapshot();
    assert_eq!(grid.display_offset, 0, "user offset untouched");
    assert_eq!(
        TerminalState::grid_row_text(&grid, 23),
        "line 39",
        "last output line sits on the bottom row"
    );
    assert_eq!(
        grid.cursor, None,
        "prompt is below the viewport → default anchor"
    );
    // The offset was restored after the snapshot.
    assert_eq!(state.display_offset(), 0);
    // Mouse mapping folds the bump in: viewport row 23 → the row
    // holding "line 39".
    state.start_selection(SelectMode::Line, 0, 23, false);
    assert_eq!(state.selection_text().as_deref(), Some("line 39\n"));
}

/// Dogfood 2026-08-15: macOS `clear` sends only `\e[H\e[2J`, which
/// pushes the screen into history instead of wiping it. The new
/// prompt on row 0 must NOT pull that history back into view.
#[test]
fn clear_without_history_wipe_shows_a_blank_screen() {
    let mut state = TerminalState::new(80, 24, 1000, ResolvedTheme::default());
    for i in 0..40 {
        state.process_bytes(format!("line {i}\r\n").as_bytes());
    }
    state.process_bytes(b"\x1b[H\x1b[2J");
    assert!(
        state.term.grid().history_size() >= 40,
        "screen went into history"
    );
    state.process_bytes(A);
    state.process_bytes(b"~ >");
    state.process_bytes(B);
    let grid = state.grid_snapshot();
    for row in 0..24 {
        assert_eq!(
            TerminalState::grid_row_text(&grid, row),
            "",
            "row {row} must be blank after clear"
        );
    }
    assert_eq!(grid.cursor, None);
    assert_eq!(state.display_offset(), 0);

    // A short block after the clear anchors on its own last row and
    // still shows nothing from before the clear.
    state.process_bytes(b"ls\r\n");
    state.process_bytes(C);
    state.process_bytes(b"a\r\nb\r\n");
    state.process_bytes(&d(0));
    state.process_bytes(A);
    state.process_bytes(b"~ >");
    state.process_bytes(B);
    let grid = state.grid_snapshot();
    assert!(TerminalState::grid_row_text(&grid, 0).starts_with("~ >ls"));
    assert_eq!(TerminalState::grid_row_text(&grid, 2), "b");
    assert_eq!(
        TerminalState::grid_row_text(&grid, 3),
        "",
        "live prompt hidden"
    );
    assert_eq!(grid.cursor, Some((0, 2)), "anchor on the last output row");
    for row in 4..24 {
        assert_eq!(TerminalState::grid_row_text(&grid, row), "");
    }
}

/// Warp keeps the block that ran `clear`; so do we. Older content
/// stays reachable by scrolling, with no blank screen in between.
#[test]
fn clear_keeps_its_own_block_and_scrolls_into_history_seamlessly() {
    let mut state = after_forty_lines_and_a_clear();
    the_clear_block_alone_is_in_view(&mut state);
    scrolling_up_slides_old_lines_in_from_the_top(&mut state);
    the_next_command_stacks_under_the_clear_block(&mut state);
}

/// Forty lines of output, then a `clear` run at a prompt, and the
/// next prompt up.
fn after_forty_lines_and_a_clear() -> TerminalState {
    let mut state = TerminalState::new(80, 24, 1000, ResolvedTheme::default());
    for i in 0..40 {
        state.process_bytes(format!("line {i}\r\n").as_bytes());
    }
    // `clear` cycle: header, then the clear itself as output.
    state.process_bytes(A);
    state.process_bytes(b"~ >");
    state.process_bytes(B);
    state.process_bytes(b"clear\r\n");
    state.process_bytes(C);
    // The exact bytes macOS `clear` emits: wipe history, home,
    // clear screen (which scrolls the visible rows INTO history).
    state.process_bytes(b"\x1b[3J\x1b[H\x1b[2J");
    state.process_bytes(&d(0));
    state.process_bytes(A);
    state.process_bytes(b"~ >");
    state.process_bytes(B);
    state
}

fn the_clear_block_alone_is_in_view(state: &mut TerminalState) {
    let grid = state.grid_snapshot();
    assert!(
        TerminalState::grid_row_text(&grid, 0).starts_with("~ >clear"),
        "the clear block is pulled back into view"
    );
    assert_eq!(grid.cursor, Some((0, 0)), "…and anchors at the bottom");
    for row in 1..24 {
        assert_eq!(TerminalState::grid_row_text(&grid, row), "", "row {row}");
    }
}

/// Scroll up: scrolled mode is a plain window — old content enters
/// at the TOP edge and slides DOWN one row per notch (no bottom
/// anchor; anchored scrolling read as "a cover being lifted"). The
/// clear block rides down with it.
fn scrolling_up_slides_old_lines_in_from_the_top(state: &mut TerminalState) {
    state.scroll_lines(1);
    let grid = state.grid_snapshot();
    assert_eq!(TerminalState::grid_row_text(&grid, 0), "line 39");
    assert!(TerminalState::grid_row_text(&grid, 1).starts_with("~ >clear"));
    assert_eq!(grid.cursor, None, "no anchor while scrolled");
    state.scroll_lines(1);
    let grid = state.grid_snapshot();
    assert_eq!(TerminalState::grid_row_text(&grid, 0), "line 38");
    assert_eq!(TerminalState::grid_row_text(&grid, 1), "line 39");
    assert!(TerminalState::grid_row_text(&grid, 2).starts_with("~ >clear"));
    assert_eq!(grid.cursor, None);
    state.scroll_to_bottom();
}

fn the_next_command_stacks_under_the_clear_block(state: &mut TerminalState) {
    state.process_bytes(b"ls\r\n");
    state.process_bytes(C);
    state.process_bytes(b"a\r\n");
    state.process_bytes(&d(0));
    state.process_bytes(A);
    state.process_bytes(b"~ >");
    state.process_bytes(B);
    let grid = state.grid_snapshot();
    assert!(TerminalState::grid_row_text(&grid, 0).starts_with("~ >clear"));
    assert!(TerminalState::grid_row_text(&grid, 1).starts_with("~ >ls"));
    assert_eq!(TerminalState::grid_row_text(&grid, 2), "a");
    assert_eq!(grid.cursor, Some((0, 2)));
}

/// A command that clears after real output (watch loops) starts the
/// view fresh at the clear instead of dragging the previous run in.
#[test]
fn chatty_command_that_clears_starts_a_fresh_view() {
    let mut state = TerminalState::new(80, 24, 1000, ResolvedTheme::default());
    state.process_bytes(A);
    state.process_bytes(b"~ >");
    state.process_bytes(B);
    state.process_bytes(b"loop\r\n");
    state.process_bytes(C);
    for i in 0..10 {
        state.process_bytes(format!("run1 {i}\r\n").as_bytes());
    }
    state.process_bytes(b"\x1b[3J\x1b[H\x1b[2J");
    state.process_bytes(b"run2 0\r\nrun2 1\r\n");
    state.process_bytes(&d(0));
    state.process_bytes(A);
    state.process_bytes(b"~ >");
    state.process_bytes(B);
    let grid = state.grid_snapshot();
    assert_eq!(TerminalState::grid_row_text(&grid, 0), "run2 0");
    assert_eq!(TerminalState::grid_row_text(&grid, 1), "run2 1");
    assert_eq!(grid.cursor, Some((0, 1)));
    assert_eq!(TerminalState::grid_row_text(&grid, 2), "");
}

#[test]
fn hidden_cursor_is_reported() {
    let mut state = TerminalState::new(80, 24, 100, ResolvedTheme::default());
    state.process_bytes(b"x");
    assert!(!state.grid_snapshot().cursor_hidden);
    state.process_bytes(b"\x1b[?25l");
    assert!(state.grid_snapshot().cursor_hidden);
    state.process_bytes(b"\x1b[?25h");
    assert!(!state.grid_snapshot().cursor_hidden);
}

#[test]
fn live_prompt_in_short_session_anchors_above_it() {
    let mut state = TerminalState::new(80, 24, 1000, ResolvedTheme::default());
    state.process_bytes(b"one\r\ntwo\r\n");
    state.process_bytes(A);
    state.process_bytes(b"~ >");
    state.process_bytes(B);
    let grid = state.grid_snapshot();
    assert_eq!(TerminalState::grid_row_text(&grid, 1), "two");
    assert_eq!(
        TerminalState::grid_row_text(&grid, 2),
        "",
        "prompt row blanked"
    );
    assert_eq!(grid.cursor, Some((0, 1)), "anchor on the last output row");
}

#[test]
fn first_prompt_of_a_session_hides_entirely() {
    let mut state = TerminalState::new(80, 24, 1000, ResolvedTheme::default());
    state.process_bytes(A);
    state.process_bytes(b"~ >");
    state.process_bytes(B);
    let grid = state.grid_snapshot();
    assert_eq!(TerminalState::grid_row_text(&grid, 0), "");
    assert_eq!(grid.cursor, None);
}

#[test]
fn blocks_disabled_leaves_the_stream_plain() {
    let mut state = TerminalState::new(80, 24, 1000, ResolvedTheme::default());
    state.set_blocks_enabled(false);
    cycle(&mut state, "P> ", "false", &[], 1);
    state.process_bytes(A);
    state.process_bytes(b"P> ");
    state.process_bytes(B);
    let grid = state.grid_snapshot();
    let theme = ResolvedTheme::default();
    assert_eq!(grid.get(0, 0).bg, theme.background);
    assert_eq!(
        TerminalState::grid_row_text(&grid, 1),
        "P>",
        "live prompt visible"
    );
    assert_eq!(grid.cursor, Some((3, 1)));
}

#[test]
fn scrolled_up_view_still_hides_live_prompt_and_keeps_offset() {
    let mut state = TerminalState::new(80, 24, 1000, ResolvedTheme::default());
    for i in 0..60 {
        state.process_bytes(format!("line {i}\r\n").as_bytes());
    }
    state.process_bytes(A);
    state.process_bytes(b"P> ");
    state.process_bytes(B);
    state.scroll_lines(10);
    let grid = state.grid_snapshot();
    assert_eq!(grid.display_offset, 10);
    // Bump 1 on top of the user's 10: 61 content rows, viewport is
    // rows 26..=49 → the bottom row shows "line 49".
    assert_eq!(TerminalState::grid_row_text(&grid, 23), "line 49");
    assert_eq!(state.display_offset(), 10, "user offset restored");
}
