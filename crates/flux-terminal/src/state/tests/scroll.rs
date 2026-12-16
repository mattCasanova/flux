//! Scrolling into the scrollback, and selecting text across it.

use super::*;

#[test]
fn scrollback_holds_history_and_offset_tracks_scrolling() {
    let mut state = TerminalState::new(80, 24, 1000, ResolvedTheme::default());
    // Push well past one screen of output.
    for i in 0..100 {
        state.process_bytes(format!("line {i}\r\n").as_bytes());
    }
    assert_eq!(state.display_offset(), 0, "tailing by default");

    state.scroll_lines(10);
    assert_eq!(state.display_offset(), 10);

    // Overshoot clamps rather than panics.
    state.scroll_lines(100_000);
    let clamped = state.display_offset();
    assert!(clamped >= 10, "offset should clamp at history top");

    // New output while scrolled up must NOT move the viewport:
    // alacritty grows the offset to keep the same lines on screen.
    state.process_bytes(b"new tail line\r\n");
    assert_eq!(state.display_offset(), clamped + 1);

    state.scroll_to_bottom();
    assert_eq!(state.display_offset(), 0);

    // The snapshot carries the offset for downstream consumers.
    let grid = state.grid_snapshot();
    assert_eq!(grid.display_offset, 0);
}

/// Regression test for the "scrolled view renders black" bug:
/// `display_iter` points are grid coords where history rows are
/// NEGATIVE lines; the snapshot must convert to viewport rows.
#[test]
fn scrolled_snapshot_shows_history_content() {
    let mut state = TerminalState::new(80, 24, 1000, ResolvedTheme::default());
    for i in 0..30 {
        state.process_bytes(format!("line {i}\r\n").as_bytes());
    }

    // Tailing: 31 logical rows, viewport shows rows 7.. => top = "line 7".
    let grid = state.grid_snapshot();
    let top: String = (0..7).map(|c| grid.get(0, c).character).collect();
    assert_eq!(top.trim_end(), "line 7");

    // Scroll 7 up: top of the viewport must show "line 0" — before
    // the coordinate fix this row came back blank.
    state.scroll_lines(7);
    let grid = state.grid_snapshot();
    let top: String = (0..7).map(|c| grid.get(0, c).character).collect();
    assert_eq!(top.trim_end(), "line 0");
    // The live cursor is below the scrolled viewport — hidden.
    assert_eq!(grid.cursor, None);
}

/// The dogfood finding that forced content-anchored selection: a
/// drag that autoscrolls must yield MORE text than one screen, and
/// the selection must survive scrolling instead of being cleared.
#[test]
fn selection_survives_scrolling_and_spans_scrollback() {
    let mut state = TerminalState::new(80, 24, 1000, ResolvedTheme::default());
    for i in 0..60 {
        state.process_bytes(format!("line {i}\r\n").as_bytes());
    }

    // The dogfood gesture: scroll up into history to the top of
    // the output first...
    state.scroll_lines(20);
    // ...anchor at the top visible row...
    state.start_selection(SelectMode::Char, 0, 0, false);
    // ...drag to the bottom edge...
    state.update_selection(79, 23, true);
    // ...and drag-autoscroll back toward the tail, re-pinning the
    // head to the bottom edge each step. The anchor stays glued to
    // its content up in history, so the selection grows.
    state.scroll_lines(-10);
    state.update_selection(79, 23, true);

    let text = state.selection_text().expect("selection has text");
    let lines: Vec<&str> = text.lines().collect();
    assert!(
        lines.len() > 24,
        "selection spans more than one screen: got {} lines",
        lines.len()
    );

    // Still selected after further scrolling — content-anchored.
    state.scroll_lines(5);
    assert!(state.selection_text().is_some());

    // And the snapshot carries SELECTION flags for visible cells.
    let grid = state.grid_snapshot();
    let any_selected = (0..grid.rows)
        .any(|r| (0..grid.cols).any(|c| grid.get(r, c).flags.contains(CellFlags::SELECTION)));
    assert!(any_selected, "highlight flags present in the viewport");
}

#[test]
fn empty_click_selection_yields_no_text() {
    let mut state = TerminalState::new(80, 24, 100, ResolvedTheme::default());
    state.process_bytes(b"hello\r\n");
    state.start_selection(SelectMode::Char, 2, 0, false);
    // No drag — degenerate selection copies nothing.
    assert_eq!(state.selection_text(), None);
}

#[test]
fn word_selection_snaps_to_boundaries() {
    let mut state = TerminalState::new(80, 24, 100, ResolvedTheme::default());
    state.process_bytes(b"alpha bravo charlie\r\n");
    // Double-click semantics: land mid-"bravo".
    state.start_selection(SelectMode::Word, 8, 0, false);
    assert_eq!(state.selection_text().as_deref(), Some("bravo"));
}

#[test]
fn zero_scrollback_keeps_offset_pinned() {
    let mut state = TerminalState::new(80, 24, 0, ResolvedTheme::default());
    for i in 0..50 {
        state.process_bytes(format!("line {i}\r\n").as_bytes());
    }
    state.scroll_lines(10);
    assert_eq!(state.display_offset(), 0, "no history to scroll into");
}
