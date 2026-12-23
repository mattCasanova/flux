use alacritty_terminal::grid::{Dimensions as _, Grid};
use alacritty_terminal::term::cell::Cell as LibraryCell;
use flux_cells::{Cell, Row};

use crate::constants::TAB;
use crate::style::{Unasked, styled};

// The screen's rows, top first, each as far as its last cell that
// is not blank. A cell holds its character, its colors and its
// marks: a mark that combines with the character is left in the
// library's cell, and the second cell of a wide character is the
// blank the library keeps there, so a cell's place in its row is
// still its column.
pub(crate) fn rows(grid: &Grid<LibraryCell>, unasked: &Unasked) -> Vec<Row> {
    let cells: Vec<Cell> = grid
        .display_iter()
        .map(|at| cell(at.cell, unasked))
        .collect();
    cells.chunks(grid.columns()).map(Row::trimmed).collect()
}

fn cell(theirs: &LibraryCell, unasked: &Unasked) -> Cell {
    let character = if theirs.c == TAB {
        Cell::BLANK.character()
    } else {
        theirs.c
    };
    styled(Cell::new(character), theirs, unasked)
}
