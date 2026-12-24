use alacritty_terminal::grid::{Dimensions as _, Grid, Row as LibraryRow};
use alacritty_terminal::index::Line;
use alacritty_terminal::term::cell::{Cell as LibraryCell, Flags};
use flux_cells::{Cell, CellKind, Row};

use crate::constants::{KINDS, TAB};
use crate::style::{Unasked, styled};

// The screen's rows from its row `first` down, top first. A cell holds its character, its
// colors, its marks and what it is of a wide character: a mark that
// combines with the character is left in the library's cell, and
// the second cell of a wide character is the blank the library
// keeps there, so a cell's place in its row is still its column.
pub(crate) fn rows_from(grid: &Grid<LibraryCell>, unasked: &Unasked, first: usize) -> Vec<Row> {
    let first = first.min(grid.screen_lines());
    span(grid, unasked, Line(0) + first, grid.screen_lines() - first)
}

// `count` rows from `first` down, which is under nought for a row
// above the screen.
pub(crate) fn span(
    grid: &Grid<LibraryCell>,
    unasked: &Unasked,
    first: Line,
    count: usize,
) -> Vec<Row> {
    let mut cells = Vec::with_capacity(grid.columns());
    (0..count)
        .map(|down| row(&grid[first + down], unasked, &mut cells))
        .collect()
}

// One row of the library's as Flux's own, whether it is on the
// screen or has left its top. A row that ends its line is given as
// far as its last cell that is not blank. One whose line goes on in
// the next is given whole: a blank at its end is a space of the
// line, and trimmed it would be gone from the middle of it. `cells`
// is room to work in, handed in so that a screen's rows are not an
// allocation each beyond the row's own.
pub(crate) fn row(
    theirs: &LibraryRow<LibraryCell>,
    unasked: &Unasked,
    cells: &mut Vec<Cell>,
) -> Row {
    cells.clear();
    cells.extend(theirs.into_iter().map(|one| cell(one, unasked)));
    if wraps(theirs) {
        Row::new(cells.clone()).wrapping()
    } else {
        Row::trimmed(cells)
    }
}

// Whether a row's line goes on in the row under it. The library
// says so in the row's last cell and reads it nowhere else, when it
// wraps the lines again at a new width (`grow_columns` and
// `shrink_columns`, `grid/resize.rs`): what is asked here is what
// it then does.
pub(crate) fn wraps(theirs: &LibraryRow<LibraryCell>) -> bool {
    theirs
        .last()
        .is_some_and(|last| last.flags.contains(Flags::WRAPLINE))
}

fn cell(theirs: &LibraryCell, unasked: &Unasked) -> Cell {
    let character = if theirs.c == TAB {
        Cell::BLANK.character()
    } else {
        theirs.c
    };
    styled(Cell::new(character), theirs, unasked).of_kind(kind(theirs.flags))
}

fn kind(flags: Flags) -> CellKind {
    KINDS
        .iter()
        .find(|(flag, _)| flags.contains(*flag))
        .map_or(CellKind::Ordinary, |(_, kind)| *kind)
}
