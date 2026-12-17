//! The block under the pointer and its dots: where the pointer finds
//! a block, what the snapshot paints for the one hovered and where it
//! says it did, and the label of how a block ended, which leaves the
//! dots' cells free whether or not they are shown. Each test names
//! the wrong build it fails on.

use super::block_ids::block_on;
use super::rerun::{prompt, ran};
use super::*;

/// The dots' character.
const DOTS: char = '⋮';

/// Two blocks and a prompt on a screen 30 wide: `$ ls` (rows 0, 1)
/// and `$ pwd` (rows 2, 3), the prompt on row 4.
fn two_blocks() -> TerminalState {
    let mut state = TerminalState::new(30, 10, 100, ResolvedTheme::default());
    ran(&mut state, "ls", &["a"]);
    ran(&mut state, "pwd", &["/"]);
    prompt(&mut state);
    state
}

/// Every (row, col) of `grid` that holds the dots.
fn dots_in(grid: &TerminalGrid) -> Vec<(usize, usize)> {
    (0..grid.rows)
        .flat_map(|row| (0..grid.cols).map(move |col| (row, col)))
        .filter(|&(row, col)| grid.get(row, col).character == DOTS)
        .collect()
}

/// The pointer finds a block by its header row or its output row,
/// none at the waiting prompt or below it, and none while the
/// alternate screen is in front. Wrong builds: an output row found as
/// no block; the waiting prompt found as a block.
#[test]
fn the_pointer_finds_a_block_by_any_of_its_rows_and_none_elsewhere() {
    let mut state = two_blocks();
    let ls = block_on(&mut state, "$ ls");
    let pwd = block_on(&mut state, "$ pwd");
    let found: Vec<Option<BlockId>> = (0..6).map(|row| state.block_at_row(row)).collect();
    state.feed(b"\x1b[?1049h");
    let _shown = state.grid_snapshot();
    let under = state.block_at_row(0);
    assert_eq!(
        (found, under),
        (
            vec![Some(ls), Some(ls), Some(pwd), Some(pwd), None, None],
            None
        )
    );
}

/// The hovered block's dots are painted in the last cell of its first
/// header row and nowhere else, in the theme's text colour, and the
/// snapshot says where; a change is told, the same block again is
/// not. Wrong builds: the dots on every block; on the output row; a
/// redraw asked for no change.
#[test]
fn the_hovered_blocks_dots_are_in_the_last_cell_of_its_first_row() {
    let mut state = two_blocks();
    let pwd = block_on(&mut state, "$ pwd");
    let told = [
        state.set_hovered_block(Some(pwd)),
        state.set_hovered_block(Some(pwd)),
    ];
    let grid = state.grid_snapshot();
    let painted = (dots_in(&grid), grid.get(2, 29).fg, state.dots());
    assert_eq!(state.hovered_block(), Some(pwd), "the block told is kept");
    let theme = ResolvedTheme::default();
    let at = Dots {
        row: 2,
        col: 29,
        on_bar: false,
        block: pwd,
    };
    assert_eq!(
        (told, painted),
        ([true, false], (vec![(2, 29)], theme.foreground, Some(at)))
    );
    assert!(state.set_hovered_block(None));
    let grid = state.grid_snapshot();
    assert_eq!((dots_in(&grid), state.dots()), (vec![], None));
}

/// The label of how a block ended ends three cells from the edge (a
/// blank, then the two kept for the dots), in the same cells with the
/// dots shown and without; the dots go in the last. Wrong build: the label moved when the dots come.
#[test]
fn the_label_stays_where_it_is_when_the_dots_come() {
    let mut state = two_blocks();
    let ls = block_on(&mut state, "$ ls");
    let row = |state: &mut TerminalState| TerminalState::grid_row_text(&state.grid_snapshot(), 0);
    let without = row(&mut state);
    state.set_hovered_block(Some(ls));
    let with = row(&mut state);
    let label_end = without.chars().count();
    assert_eq!(
        (label_end, with, without.ends_with("ms")),
        (27, format!("{without}  {DOTS}"), true)
    );
}

/// A first row full to its last cell, a right prompt or a long
/// command, gets the dots over that cell, in the theme's text colour
/// whatever colour the cell had. Wrong builds: no dots where the cells
/// are not blank; the dots in the colour of the cell under them.
#[test]
fn the_dots_cover_a_full_first_row() {
    let mut state = TerminalState::new(20, 10, 100, ResolvedTheme::default());
    let line = format!("echo {}", "z".repeat(13));
    cycle(&mut state, "\x1b[31m$ ", &line, &["z"], 0);
    prompt(&mut state);
    let id = block_on(&mut state, "$ echo");
    let red = state.grid_snapshot().get(0, 19).fg;
    state.set_hovered_block(Some(id));
    let grid = state.grid_snapshot();
    let first = TerminalState::grid_row_text(&grid, 0);
    let theme = ResolvedTheme::default();
    assert_ne!(red, theme.foreground, "the row is in another colour");
    assert_eq!(
        (first, grid.get(0, 19).fg),
        (format!("$ echo {}{DOTS}", "z".repeat(12)), theme.foreground)
    );
}

/// With the view scrolled up, the dots are on the hovered block's
/// first row where the view shows it. Wrong builds: the row worked out
/// as if the view were at the bottom.
#[test]
fn the_dots_follow_the_view_scrolled_up() {
    let mut state = TerminalState::new(30, 6, 100, ResolvedTheme::default());
    ran(&mut state, "ls", &["a"]);
    for i in 0..8 {
        ran(&mut state, &format!("echo {i}"), &["x"]);
    }
    prompt(&mut state);
    state.scroll_lines(100);
    let ls = block_on(&mut state, "$ ls");
    state.set_hovered_block(Some(ls));
    let grid = state.grid_snapshot();
    let at = state.dots().map(|dots| (dots.row, dots.col));
    assert_eq!((dots_in(&grid), at), (vec![(0, 29)], Some((0, 29))));
}

/// Over the second half of a wide character, the dots' cell is made
/// plain and the first half is blanked, neither left flagged as half
/// of a pair. Wrong build: the flags left, so the renderer draws the
/// wide character over the dots.
#[test]
fn the_dots_over_a_wide_character_leave_a_plain_cell() {
    let mut state = TerminalState::new(20, 10, 100, ResolvedTheme::default());
    let line = format!("echo {}日", "z".repeat(11));
    ran(&mut state, &line, &["z"]);
    prompt(&mut state);
    let id = block_on(&mut state, "$ echo");
    let before = state.grid_snapshot();
    let pair = [before.get(0, 18).flags, before.get(0, 19).flags];
    state.set_hovered_block(Some(id));
    let grid = state.grid_snapshot();
    let wide = CellFlags::WIDE_CHAR | CellFlags::WIDE_SPACER | CellFlags::JOINED;
    let cells: Vec<(char, bool)> = (18..20)
        .map(|col| grid.get(0, col))
        .map(|cell| (cell.character, cell.flags.intersects(wide)))
        .collect();
    assert_eq!(
        pair.map(|flags| flags.intersects(wide)),
        [true, true],
        "the pair is built"
    );
    assert_eq!(cells, [(' ', false), (DOTS, false)]);
}

/// A pane three columns wide shows no dots. Wrong build: dots in a
/// pane too narrow to keep cells for them.
#[test]
fn a_pane_three_columns_wide_shows_no_dots() {
    let mut state = TerminalState::new(3, 10, 100, ResolvedTheme::default());
    ran(&mut state, "ls", &["a"]);
    prompt(&mut state);
    let _shown = state.grid_snapshot();
    let id = state.block_at_row(0).expect("the block");
    state.set_hovered_block(Some(id));
    let grid = state.grid_snapshot();
    assert_eq!((dots_in(&grid), state.dots()), (vec![], None));
}

/// With the hovered block's header scrolled off the top, its dots
/// are on the header that sticks there, and the snapshot says so;
/// with another block hovered, the bar has none. Wrong builds: the
/// bar's dots for any block; none on the bar.
#[test]
fn the_header_that_sticks_to_the_top_has_the_dots_of_its_block_alone() {
    let mut state = TerminalState::new(30, 6, 100, ResolvedTheme::default());
    let rows: Vec<String> = (0..10).map(|i| format!("row {i}")).collect();
    let rows: Vec<&str> = rows.iter().map(String::as_str).collect();
    ran(&mut state, "seq", &rows);
    prompt(&mut state);
    let _shown = state.grid_snapshot();
    let seq = state.block_at_row(0).expect("an output row of seq");
    state.set_hovered_block(Some(seq));
    let grid = state.grid_snapshot();
    let shown = grid.sticky_header.as_ref().map(|bar| bar.dots);
    let at = Dots {
        row: 0,
        col: 29,
        on_bar: true,
        block: seq,
    };
    assert_eq!(
        (shown, dots_in(&grid), state.dots()),
        (Some(true), vec![], Some(at))
    );
    let mut other = TerminalState::new(30, 6, 100, ResolvedTheme::default());
    ran(&mut other, "seq", &rows);
    ran(&mut other, "ls", &["a"]);
    let ls = block_on(&mut other, "$ ls");
    other.set_hovered_block(Some(ls));
    let grid = other.grid_snapshot();
    let shown = grid.sticky_header.as_ref().map(|bar| bar.dots);
    assert_eq!(shown, Some(false));
}
