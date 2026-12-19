//! The viewport: paging through the scrollback, and what each way of
//! selecting takes, at the tail and scrolled.

use super::*;

/// Sixty numbered lines on a 24-row screen: `w0` .. `w59`, then the
/// cursor on a blank row. History holds 37 lines.
fn sixty_lines() -> TerminalState {
    let mut state = TerminalState::new(20, 24, 1000, ResolvedTheme::default());
    for i in 0..60 {
        state.feed(format!("w{i}\r\n").as_bytes());
    }
    state
}

#[test]
fn paging_moves_a_screen_at_a_time_and_stops_at_both_ends() {
    let mut state = sixty_lines();
    let mut seen = Vec::new();
    state.scroll_page_up();
    seen.push(state.display_offset());
    state.scroll_page_up();
    seen.push(state.display_offset());
    state.scroll_page_down();
    seen.push(state.display_offset());
    state.scroll_lines(-3);
    seen.push(state.display_offset());
    state.scroll_page_down();
    seen.push(state.display_offset());
    state.scroll_lines(7);
    state.scroll_to_bottom();
    seen.push(state.display_offset());
    // A page is 24 rows; the history is 37 lines deep.
    assert_eq!(seen, [24, 37, 13, 10, 0, 0]);
}

/// The text each kind of selection takes from `alpha bravo` over
/// `delta echo`, begun at one cell and dragged to another.
#[test]
fn each_selection_mode_takes_its_own_shape() {
    // (mode, begun at (col, row), dragged to (col, row), the text)
    let cases = [
        (SelectMode::Char, (1, 0), (3, 0), "lph"),
        (SelectMode::Char, (8, 0), (1, 1), "avo\nde"),
        (SelectMode::Word, (8, 0), (8, 0), "bravo"),
        (SelectMode::Word, (1, 0), (8, 1), "alpha bravo\ndelta echo"),
        (SelectMode::Line, (8, 0), (8, 0), "alpha bravo\n"),
        (SelectMode::Block, (1, 0), (3, 1), "lph\nelt"),
    ];
    for (mode, from, to, text) in cases {
        let mut state = TerminalState::new(20, 4, 100, ResolvedTheme::default());
        state.feed(b"alpha bravo\r\ndelta echo\r\n");
        state.start_selection(mode, from.0, from.1, false);
        state.update_selection(to.0, to.1, true);
        assert_eq!(state.selection_text().as_deref(), Some(text), "{mode:?}");
    }
}

/// Which half of a cell the pointer is in decides whether the cell
/// is taken: the left half of the first cell takes it, the right
/// half leaves it; the other way round at the far end.
#[test]
fn the_half_of_the_cell_under_the_pointer_sets_the_edge() {
    // (right half at the start, right half at the end, the text)
    let cases = [
        (false, true, Some("ell")),
        (true, true, Some("ll")),
        (false, false, Some("el")),
        (true, false, Some("l")),
    ];
    for (start_right, end_right, text) in cases {
        let mut state = TerminalState::new(20, 4, 100, ResolvedTheme::default());
        state.feed(b"hello\r\n");
        state.start_selection(SelectMode::Char, 1, 0, start_right);
        state.update_selection(3, 0, end_right);
        assert_eq!(
            state.selection_text().as_deref(),
            text,
            "{start_right} {end_right}"
        );
    }
}

#[test]
fn a_selection_is_there_until_it_is_cleared() {
    let mut state = TerminalState::new(20, 4, 100, ResolvedTheme::default());
    state.feed(b"hello\r\n");
    let mut seen = vec![state.has_selection()];
    // Dragging with nothing begun selects nothing.
    state.update_selection(3, 0, true);
    seen.push(state.has_selection());
    state.start_selection(SelectMode::Char, 1, 0, false);
    seen.push(state.has_selection());
    state.clear_terminal_selection();
    seen.push(state.has_selection());
    assert_eq!(seen, [false, false, true, false]);
    assert_eq!(state.selection_text(), None);
}

/// A click lands on the row that is painted there: the row of the
/// viewport less how far the view is scrolled, and less the rows the
/// last snapshot pulled down to cover the hidden prompt.
#[test]
fn a_click_selects_what_is_painted_under_it() {
    // Scrolled, no blocks: the view's top row is line 37 - 5 back.
    let mut state = sixty_lines();
    state.scroll_lines(5);
    let grid = state.grid_snapshot();
    assert_eq!(TerminalState::grid_row_text(&grid, 20), "w52");
    state.start_selection(SelectMode::Word, 0, 20, false);
    assert_eq!(state.selection_text().as_deref(), Some("w52"));

    // A full screen at a prompt: the prompt's row is hidden and the
    // rows above it are painted one row lower.
    let mut state = TerminalState::new(20, 24, 1000, ResolvedTheme::default());
    let lines: Vec<String> = (0..40).map(|i| format!("w{i}")).collect();
    let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
    cycle(&mut state, "$ ", "run", &lines, 0);
    state.feed(A);
    state.feed(b"$ ");
    state.feed(B);
    let mut picked = Vec::new();
    for scrolled in [0, 5] {
        state.scroll_to_bottom();
        state.scroll_lines(scrolled);
        let grid = state.grid_snapshot();
        state.start_selection(SelectMode::Word, 0, 23, false);
        picked.push((
            TerminalState::grid_row_text(&grid, 23),
            state.selection_text().unwrap_or_default(),
        ));
    }
    let both = |text: &str| (text.to_string(), text.to_string());
    assert_eq!(picked, [both("w39"), both("w34")]);
}
