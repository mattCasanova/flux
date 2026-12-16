//! What a snapshot shows of the screen: the rows pulled down over
//! the hidden prompt, the prompt's rows blanked, the row the content
//! is anchored on, and what is left alone on the alternate screen or
//! with blocks off.

use log::Level;

use super::*;
use crate::test_log::{at, logged};

/// A command with `lines` rows of output (`w0`, `w1`, ..) and then a
/// prompt, on a screen 20 wide and 24 high.
fn at_a_prompt_after(lines: usize, prompt: &str) -> TerminalState {
    let mut state = TerminalState::new(20, 24, 1000, ResolvedTheme::default());
    let output: Vec<String> = (0..lines).map(|i| format!("w{i}")).collect();
    let output: Vec<&str> = output.iter().map(String::as_str).collect();
    cycle(&mut state, "$ ", "run", &output, 0);
    state.feed(A);
    state.feed(prompt.as_bytes());
    state.feed(B);
    state
}

/// The (row, col) of every cell of `grid` that wears `flag`.
fn flagged(grid: &TerminalGrid, flag: CellFlags) -> Vec<(usize, usize)> {
    (0..grid.rows)
        .flat_map(|row| (0..grid.cols).map(move |col| (row, col)))
        .filter(|&(row, col)| grid.get(row, col).flags.contains(flag))
        .collect()
}

/// Header, 23 rows of output and the prompt: one row more than the
/// screen. The prompt's row is hidden and the 24 rows above it are
/// shown, the header on the top row: tinted there, the search's
/// match flagged where it is painted, and no header pinned.
#[test]
fn a_full_screen_at_a_prompt_is_painted_one_row_down() {
    let mut state = at_a_prompt_after(23, "$ ");
    assert!(state.search_set("w22"));
    let (grid, log) = logged(|| state.grid_snapshot());
    assert_eq!(at(&log, Level::Error), Vec::<&str>::new());
    let theme = ResolvedTheme::default();
    let seen = (
        (state.view_bump, state.display_offset()),
        (grid.display_offset, grid.history_size),
        TerminalState::grid_row_text(&grid, 0).starts_with("$ run "),
        TerminalState::grid_row_text(&grid, 23),
        (grid.cursor, grid.sticky_header.clone()),
        flagged(&grid, CellFlags::SEARCH_FOCUS),
        (grid.get(0, 0).bg, grid.get(1, 0).bg),
        flagged(&grid, CellFlags::BOLD).first().copied(),
    );
    let wanted = (
        (1, 0),
        (0, 1),
        true,
        "w22".to_string(),
        (None, None),
        vec![(23, 0), (23, 1), (23, 2)],
        (theme.block_header, theme.background),
        Some((0, 2)),
    );
    assert_eq!(seen, wanted);
}

/// The rows pulled down are put back after each snapshot, and the
/// snapshot says how far the user scrolled, not how far it looked.
#[test]
fn a_snapshot_leaves_the_view_where_the_user_scrolled_it() {
    let mut state = at_a_prompt_after(40, "$ ");
    let mut seen = Vec::new();
    for scrolled in [0, 1, 5] {
        state.scroll_to_bottom();
        state.scroll_lines(scrolled);
        let grid = state.grid_snapshot();
        seen.push((
            (state.display_offset(), grid.display_offset, state.view_bump),
            TerminalState::grid_row_text(&grid, 23),
            grid.cursor,
        ));
    }
    let row = |text: &str| text.to_string();
    assert_eq!(
        seen,
        [
            ((0, 0, 1), row("w39"), None),
            ((1, 1, 1), row("w38"), None),
            ((5, 5, 1), row("w34"), None),
        ]
    );
    assert_eq!(state.grid_snapshot().history_size, 18);
}

/// How many rows of history are pulled down: as many as the hidden
/// prompt leaves blank, when the prompt is on the screen.
#[test]
fn as_many_rows_are_pulled_down_as_the_prompt_leaves_blank() {
    let two_rows = at_a_prompt_after(40, "top\r\n$ ");
    // The prompt's first row is off the top: twenty typed lines
    // (no command has started) pushed it into the history.
    let mut pushed_off = at_a_prompt_after(40, "$ ");
    for _ in 0..30 {
        pushed_off.feed(b"typed\r\n");
    }
    let mut running = at_a_prompt_after(40, "$ ");
    running.feed(b"next\r\n");
    running.feed(C);
    let mut blocks_off = at_a_prompt_after(40, "$ ");
    blocks_off.set_blocks_enabled(false);
    let short = at_a_prompt_after(3, "$ ");

    let look = |mut state: TerminalState| {
        let grid = state.grid_snapshot();
        (
            state.view_bump,
            TerminalState::grid_row_text(&grid, 22),
            TerminalState::grid_row_text(&grid, 23),
            grid.cursor,
        )
    };
    let seen = [
        look(two_rows),
        look(pushed_off),
        look(running),
        look(blocks_off),
        look(short),
    ];
    let row =
        |bump, above: &str, last: &str, cursor| (bump, above.to_string(), last.to_string(), cursor);
    assert_eq!(
        seen,
        [
            row(2, "w38", "w39", None),
            row(0, "typed", "", None),
            row(0, "$ next", "", Some((0, 23))),
            row(0, "w39", "$", Some((2, 23))),
            row(0, "", "", Some((0, 3))),
        ]
    );
}

/// The hidden prompt's lines, the rows pulled down, whether the view
/// is at the tail; then the rows blanked and the anchor.
type Blanking = (
    (i64, i64),
    usize,
    bool,
    &'static [usize],
    Option<(usize, usize)>,
);

/// The rows of the hidden prompt that are in view are blanked in the
/// theme's plain colors, and the anchor is the row above the first
/// of them: only at the tail, and only if there is such a row.
#[test]
fn the_hidden_prompts_rows_are_blanked_and_the_row_above_is_the_anchor() {
    let theme = ResolvedTheme::default();
    let state = TerminalState::new(3, 4, 100, theme.clone());
    let blank = CellData {
        character: ' ',
        fg: theme.foreground,
        bg: theme.background,
        flags: CellFlags::empty(),
    };
    let cases: [Blanking; 9] = [
        ((2, 3), 0, true, &[2, 3], Some((0, 1))),
        ((2, 3), 0, false, &[2, 3], None),
        ((1, 1), 1, true, &[2], Some((0, 1))),
        ((1, 2), 0, true, &[1, 2], Some((0, 0))),
        ((0, 1), 0, true, &[0, 1], None),
        ((-2, 1), 0, true, &[0, 1], None),
        ((2, 9), 0, true, &[2, 3], Some((0, 1))),
        ((2, 3), 2, true, &[], None),
        ((3, 3), 1, true, &[], None),
    ];
    for (hidden, pulled, at_tail, rows, anchor) in cases {
        let mut grid = TerminalGrid::new(3, 4);
        grid.cursor = Some((2, 2));
        let before = *grid.get(0, 0);
        assert_ne!(before, blank);
        let ((), log) = logged(|| state.blank_hidden_prompt(&mut grid, hidden, pulled, at_tail));
        let blanked: Vec<usize> = (0..4)
            .filter(|&row| (0..3).all(|col| *grid.get(row, col) == blank))
            .collect();
        let untouched = grid.cells.iter().filter(|cell| **cell == before).count();
        assert_eq!(
            (
                blanked,
                untouched,
                grid.cursor,
                at(&log, Level::Error).len()
            ),
            (rows.to_vec(), 12 - 3 * rows.len(), anchor, 0),
            "{hidden:?} {pulled} {at_tail}"
        );
    }
}

/// A URL in the hidden prompt is not on show, so it is no link; one
/// in the rows above it is, on the cells where it is painted.
#[test]
fn a_link_in_the_hidden_prompt_is_not_offered() {
    let mut state = TerminalState::new(30, 6, 100, ResolvedTheme::default());
    cycle(
        &mut state,
        "$ ",
        "run",
        &["x", "at https://a.example/ ok"],
        0,
    );
    state.feed(A);
    state.feed(b"https://b.example/ $ ");
    state.feed(B);
    let grid = state.grid_snapshot();
    let links: Vec<(&str, (usize, usize))> = grid
        .links
        .iter()
        .map(|link| (link.target.as_str(), link.cells[0]))
        .collect();
    assert_eq!(links, [("https://a.example/", (2, 3))]);
    assert_eq!(
        TerminalState::grid_row_text(&grid, 3),
        "",
        "the prompt is hidden"
    );
    let underlined: Vec<(usize, usize)> = (3..21).map(|col| (2, col)).collect();
    assert_eq!(flagged(&grid, CellFlags::UNDERLINE), underlined);
}

/// A block stays selected from one snapshot to the next while it is
/// there; once the scrollback has dropped it, nothing is selected.
#[test]
fn the_selection_of_a_block_ends_when_the_block_is_gone() {
    let mut state = TerminalState::new(20, 4, 5, ResolvedTheme::default());
    cycle(&mut state, "$ ", "one", &["a"], 0);
    assert!(state.select_block_step(-1));
    drop(state.grid_snapshot());
    let mut seen = vec![state.has_block_selection()];
    let lines: Vec<String> = (0..30).map(|i| format!("w{i}")).collect();
    let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
    cycle(&mut state, "$ ", "two", &lines, 0);
    assert_eq!(state.debug_spans().len(), 1, "the first block is dropped");
    drop(state.grid_snapshot());
    seen.push(state.has_block_selection());
    assert_eq!(seen, [true, false]);
}

/// A full-screen program's screen is shown as it is: no header's
/// tint or bold on its rows, nothing pulled down, no header pinned.
/// The same with blocks turned off.
#[test]
fn the_alternate_screen_and_a_pane_with_blocks_off_are_left_plain() {
    let theme = ResolvedTheme::default();
    let mut on_alt = TerminalState::new(20, 24, 1000, theme.clone());
    on_alt.feed(A);
    on_alt.feed(b"$ ");
    on_alt.feed(B);
    on_alt.feed(b"vim\r\n");
    on_alt.feed(C);
    on_alt.feed(b"\x1b[?1049h\x1b[Hhello");
    // A command still running, 40 rows of output under its header:
    // the header on the top row, then one row further down.
    let blocks_off = |scrolled| {
        let mut state = at_a_prompt_after(40, "$ ");
        state.feed(b"tail\r\n");
        state.feed(C);
        for i in 0..40 {
            state.feed(format!("t{i}\r\n").as_bytes());
        }
        state.set_blocks_enabled(false);
        state.scroll_lines(scrolled);
        state
    };

    let look = |mut state: TerminalState| {
        let grid = state.grid_snapshot();
        (
            TerminalState::grid_row_text(&grid, 0),
            (grid.get(0, 0).bg, grid.get(0, 3).flags),
            (state.view_bump, grid.sticky_header),
        )
    };
    let seen = [look(on_alt), look(blocks_off(18)), look(blocks_off(17))];
    let plain = (theme.background, CellFlags::empty());
    assert_eq!(
        seen,
        [
            ("hello".to_string(), plain, (0, None)),
            ("$ tail".to_string(), plain, (0, None)),
            ("t0".to_string(), plain, (0, None)),
        ]
    );
}
