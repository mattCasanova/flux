//! Blocks: stepping and selecting them, copying their output, and
//! the header each wears (tint, outcome, duration, sticky).

use super::*;
use crate::state::view::format_duration;

#[test]
fn block_command_at_row_reads_the_echo_and_scroll_to_block_steps() {
    let mut state = TerminalState::new(80, 24, 1000, ResolvedTheme::default());
    cycle(&mut state, "~ >", "echo one", &["one"], 0);
    for i in 0..30 {
        state.process_bytes(format!("filler {i}\r\n").as_bytes());
    }
    // Wait — filler here is inside no span; give it a real cycle.
    cycle(&mut state, "~ >", "ls -la /tmp", &["a", "b"], 0);
    state.process_bytes(A);
    state.process_bytes(b"~ >");
    state.process_bytes(B);

    // At the tail: the `ls -la /tmp` header is visible; find its row.
    let grid = state.grid_snapshot();
    let header_row = (0..grid.rows)
        .find(|&r| TerminalState::grid_row_text(&grid, r).starts_with("~ >ls -la /tmp"))
        .expect("ls header visible");
    assert_eq!(
        state.block_command_at_row(header_row).as_deref(),
        Some("ls -la /tmp")
    );
    assert_eq!(
        state.block_command_at_row(header_row + 1),
        None,
        "output row"
    );

    // Previous block: the `ls` header is on the live screen (can't
    // be scrolled to the top), so the first hop is `echo one`.
    assert!(state.scroll_to_block(-1), "there is a previous block");
    let grid = state.grid_snapshot();
    assert!(TerminalState::grid_row_text(&grid, 0).starts_with("~ >echo one"));
    assert!(!state.scroll_to_block(-1), "no block above the first");
    // Next: the `ls` header lives on the live screen, so the closest
    // the viewport can get is the tail (offset 0) with it visible.
    assert!(state.scroll_to_block(1));
    assert_eq!(state.display_offset(), 0);
    let grid = state.grid_snapshot();
    assert!(
        (0..grid.rows)
            .any(|r| TerminalState::grid_row_text(&grid, r).starts_with("~ >ls -la /tmp"))
    );
}

#[test]
fn click_selects_a_block_by_any_of_its_rows_and_copy_gets_it_all() {
    let mut state = TerminalState::new(80, 24, 1000, ResolvedTheme::default());
    cycle(&mut state, "~ >", "ls", &["a", "b"], 0);
    cycle(&mut state, "~ >", "true", &[], 0);
    state.process_bytes(A);
    state.process_bytes(b"~ >");
    state.process_bytes(B);
    let grid = state.grid_snapshot();
    let header_row = (0..grid.rows)
        .find(|&r| TerminalState::grid_row_text(&grid, r).starts_with("~ >ls"))
        .expect("ls header visible");

    // Output rows select the same block as the header row.
    assert!(state.select_block_at_row(header_row + 1));
    let text = state.selected_block_text().expect("block selected");
    assert!(text.starts_with("~ >ls"), "{text:?}");
    assert!(
        text.contains("\na\n") && text.trim_end().ends_with('b'),
        "{text:?}"
    );

    // The highlight tints every row of the block, not just headers.
    let grid = state.grid_snapshot();
    let theme = ResolvedTheme::default();
    let plain_output_bg = grid.get(header_row + 3, 0).bg; // `true` block's rows
    assert_ne!(
        grid.get(header_row + 1, 0).bg,
        theme.background,
        "selected output row is tinted"
    );
    let _ = plain_output_bg;

    // A row in no block reports false (caller clears).
    assert!(!state.select_block_at_row(23));
    state.clear_block_selection();
    assert!(!state.has_block_selection());
}

#[test]
fn block_selection_steps_with_clamping_and_scrolls_into_view() {
    let mut state = TerminalState::new(80, 24, 1000, ResolvedTheme::default());
    let filler: Vec<String> = (0..30).map(|i| format!("x {i}")).collect();
    let refs: Vec<&str> = filler.iter().map(String::as_str).collect();
    cycle(&mut state, "~ >", "old", &refs, 0);
    cycle(&mut state, "~ >", "new", &["y"], 0);
    state.process_bytes(A);
    state.process_bytes(b"~ >");
    state.process_bytes(B);

    // Nothing selected + step selects the NEWEST block.
    assert!(state.select_block_step(-1));
    let text = state.selected_block_text().unwrap();
    assert!(text.starts_with("~ >new"), "{text:?}");
    // Up again: the older block, scrolled into view.
    assert!(state.select_block_step(-1));
    let text = state.selected_block_text().unwrap();
    assert!(text.starts_with("~ >old"), "{text:?}");
    assert!(state.display_offset() > 0, "scrolled up to show it");
    // Clamped at the oldest.
    assert!(!state.select_block_step(-1));
    // Back down to the newest, then clamp.
    assert!(state.select_block_step(1));
    assert!(!state.select_block_step(1));
}

#[test]
fn last_block_output_returns_exactly_the_output() {
    let mut state = TerminalState::new(80, 24, 1000, ResolvedTheme::default());
    cycle(&mut state, "~ >", "printf hi", &["hi there", "line 2"], 0);
    state.process_bytes(A);
    state.process_bytes(b"~ >");
    state.process_bytes(B);
    assert_eq!(
        state.last_block_output().as_deref(),
        Some("hi there\nline 2")
    );
    // A finished block with no output yields None, falling back to
    // the previous block is NOT wanted (copy what just happened).
    cycle(&mut state, "~ >", "true", &[], 0);
    assert_eq!(state.last_block_output(), None);
}

#[test]
fn sticky_header_appears_only_when_the_block_header_scrolls_off() {
    let mut state = TerminalState::new(80, 24, 1000, ResolvedTheme::default());
    let output: Vec<String> = (0..40).map(|i| format!("out {i}")).collect();
    let refs: Vec<&str> = output.iter().map(String::as_str).collect();
    cycle(&mut state, "~ >", "make world", &refs, 0);
    state.process_bytes(A);
    state.process_bytes(b"~ >");
    state.process_bytes(B);

    // Tail: the header is off-screen above; its output fills the view.
    let grid = state.grid_snapshot();
    let sticky = grid.sticky_header.expect("output spans the top");
    assert_eq!(sticky.command, "make world");
    assert!(!sticky.failed);
    assert!(!sticky.running);

    // Scroll up until the real header row is at the top: no sticky.
    assert!(state.scroll_to_block(-1));
    let grid = state.grid_snapshot();
    assert!(TerminalState::grid_row_text(&grid, 0).starts_with("~ >make world"));
    assert!(grid.sticky_header.is_none(), "own header visible");
    state.scroll_to_bottom();
}

#[test]
fn sticky_header_marks_failed_and_running_blocks() {
    let mut state = TerminalState::new(80, 24, 1000, ResolvedTheme::default());
    let output: Vec<String> = (0..30).map(|i| format!("err {i}")).collect();
    let refs: Vec<&str> = output.iter().map(String::as_str).collect();
    cycle(&mut state, "~ >", "bad cmd", &refs, 2);
    state.process_bytes(A);
    state.process_bytes(b"~ >");
    state.process_bytes(B);
    let grid = state.grid_snapshot();
    let sticky = grid.sticky_header.expect("failed block spans top");
    assert!(sticky.failed);

    // A still-running command that overflowed the screen.
    let mut state = TerminalState::new(80, 24, 1000, ResolvedTheme::default());
    state.process_bytes(A);
    state.process_bytes(b"~ >");
    state.process_bytes(B);
    state.process_bytes(b"tail -f log\r\n");
    state.process_bytes(C);
    for i in 0..40 {
        state.process_bytes(format!("line {i}\r\n").as_bytes());
    }
    let grid = state.grid_snapshot();
    let sticky = grid.sticky_header.expect("running block spans top");
    assert!(sticky.running);
    assert_eq!(sticky.command, "tail -f log");
}

#[test]
fn closed_blocks_carry_a_duration_and_header_shows_it() {
    let mut state = TerminalState::new(40, 24, 1000, ResolvedTheme::default());
    cycle(&mut state, "P> ", "true", &[], 0);
    let span = state.tracker().spans().next().copied().unwrap();
    assert!(span.duration.is_some(), "C..D wall time recorded");
    // Success label: dim duration right-aligned on the header row.
    let grid = state.grid_snapshot();
    let tail: String = (30..40).map(|c| grid.get(0, c).character).collect();
    assert!(
        tail.trim_end().ends_with("ms") || tail.trim_end().ends_with('s'),
        "duration label present: {tail:?}"
    );
    let theme = ResolvedTheme::default();
    let label_col = (30..40).find(|&c| grid.get(0, c).character != ' ').unwrap();
    assert_eq!(grid.get(0, label_col).fg, theme.ansi(8), "dim, not red");
}

#[test]
fn format_duration_ranges() {
    use std::time::Duration;
    assert_eq!(format_duration(Duration::from_millis(7)), "7ms");
    assert_eq!(format_duration(Duration::from_millis(1_240)), "1.2s");
    assert_eq!(format_duration(Duration::from_secs(83)), "1m23s");
}

#[test]
fn prompt_reappears_as_header_once_command_runs() {
    let mut state = TerminalState::new(80, 24, 1000, ResolvedTheme::default());
    state.process_bytes(A);
    state.process_bytes(b"~ >");
    state.process_bytes(B);
    state.process_bytes(b"sleep 1\r\n");
    state.process_bytes(C);
    let grid = state.grid_snapshot();
    assert_eq!(TerminalState::grid_row_text(&grid, 0), "~ >sleep 1");
    let theme = ResolvedTheme::default();
    assert_eq!(grid.get(0, 0).bg, theme.block_header, "header tinted");
    assert!(grid.get(0, 3).flags.contains(CellFlags::BOLD), "echo bold");
    assert!(
        !grid.get(0, 0).flags.contains(CellFlags::BOLD),
        "prompt not bold"
    );
    assert_eq!(
        grid.cursor,
        Some((0, 1)),
        "real cursor row anchors while running"
    );
}

#[test]
fn failed_command_gets_red_header_and_exit_label() {
    let mut state = TerminalState::new(40, 24, 1000, ResolvedTheme::default());
    cycle(&mut state, "P> ", "false", &[], 1);
    cycle(&mut state, "P> ", "true", &["ok"], 0);
    let theme = ResolvedTheme::default();
    let grid = state.grid_snapshot();
    // Row 0: failed header with `✘ 1 · <duration>` at the right edge.
    assert_eq!(grid.get(0, 0).bg, theme.block_failed);
    let row0 = TerminalState::grid_row_text(&grid, 0);
    assert!(row0.contains("✘ 1 ·"), "exit + duration: {row0:?}");
    assert!(row0.ends_with("ms") || row0.ends_with('s'));
    let label_col = (20..40).find(|&c| grid.get(0, c).character == '✘').unwrap();
    assert_eq!(grid.get(0, label_col).fg, theme.ansi(1));
    // Row 1: successful header with a dim duration.
    assert_eq!(grid.get(1, 0).bg, theme.block_header);
    let row1 = TerminalState::grid_row_text(&grid, 1);
    assert!(row1.ends_with("ms") || row1.ends_with('s'), "{row1:?}");
    // Row 2: output, untinted.
    assert_eq!(TerminalState::grid_row_text(&grid, 2), "ok");
    assert_eq!(grid.get(2, 0).bg, theme.background);
}

#[test]
fn exit_label_yields_to_a_right_prompt() {
    let mut state = TerminalState::new(20, 24, 1000, ResolvedTheme::default());
    // Prompt fills the row to the right edge (RPROMPT-style).
    cycle(&mut state, "P>             14:02", "", &[], 2);
    let grid = state.grid_snapshot();
    let tail: String = (15..20).map(|c| grid.get(0, c).character).collect();
    assert_eq!(tail, "14:02", "no room → no label");
    assert_eq!(grid.get(0, 0).bg, ResolvedTheme::default().block_failed);
}

/// A block's text is read from the grid a row at a time. A row
/// number past the bottom of the screen names no row of the grid:
/// it is left out, not asked for (asking ends the program).
#[test]
fn a_row_below_the_screen_is_not_read() {
    let mut state = TerminalState::new(20, 4, 100, ResolvedTheme::default());
    state.process_bytes(b"one\r\ntwo\r\n");
    let history = state.term.grid().history_size();
    let first = state.tracker.abs(history, 0);
    // The screen is four rows; ask for forty.
    let text = state.rows_as_text(first..=first + 40, history, 0);
    assert_eq!(text, "one\ntwo", "the screen's rows and no more");
}
