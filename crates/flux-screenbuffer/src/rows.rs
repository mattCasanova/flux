use alacritty_terminal::grid::{Dimensions as _, Grid};
use alacritty_terminal::term::cell::Cell as Written;
use flux_cells::{Cell, Row};

use crate::constants::TAB;

// The screen's rows, top first, each as far as its last cell that
// is not blank. A cell holds its character and no more yet: a mark
// that combines with it is left in the library's cell, and the
// second cell of a wide character is the blank the library keeps
// there, so a cell's place in its row is still its column.
pub(crate) fn rows(grid: &Grid<Written>) -> Vec<Row> {
    let cells: Vec<Cell> = grid.display_iter().map(|at| cell(at.cell)).collect();
    cells.chunks(grid.columns()).map(row).collect()
}

const fn cell(written: &Written) -> Cell {
    if written.c == TAB {
        Cell::BLANK
    } else {
        Cell::new(written.c)
    }
}

fn row(cells: &[Cell]) -> Row {
    let written = cells
        .iter()
        .rposition(|cell| !cell.is_blank())
        .map_or(0, |last| last + 1);
    Row::new(cells.iter().take(written).copied().collect())
}
