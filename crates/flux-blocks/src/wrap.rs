use std::mem;

use flux_cells::{Cell, CellKind, Row};

use crate::constants::{LEAST_WIDTH, WIDE_CELLS};
use crate::line::Line;

// A line as rows of a screen `width` cells wide, top first: every
// row but the last says the line goes on, and is `width` cells.
//
// The rule is the one the terminal's library wraps a screen's own
// lines by when its width changes (`alacritty_terminal` 0.26.0,
// `grid/resize.rs`, `shrink_columns` and `grow_columns`), so the
// lines kept above a screen and the lines on it break at the same
// places. A row takes cells until it is full. A wide character
// that would have its first cell in the row's last column leaves a
// spacer there and starts the next row (lines 289 to 298, and 149
// to 162 for a row that grows). A spacer left at an edge by another
// width is gone (lines 136 to 143, and 300 to 312): a line holds
// none (`Line`).
//
// A line that has ended gives a last row as long as what is left of
// it, and one row of no cells where it is empty. An open line's
// last row says that it goes on, as its rest is still to come.
//
// A width under two cells is taken as two.
#[must_use]
pub fn wrap(line: &Line, width: u16) -> Vec<Row> {
    let width = usize::from(width.max(LEAST_WIDTH));
    let mut rows = Vec::with_capacity(line.cells().div_ceil(width).max(1));
    let mut cells = Vec::with_capacity(width.min(line.cells()));
    for (character, span) in line.characters() {
        if cells.len() + span.cells_each() > width {
            if cells.len() < width {
                cells.push(Cell::BLANK.of_kind(CellKind::EdgeSpacer));
            }
            let full = mem::replace(&mut cells, Vec::with_capacity(width));
            rows.push(Row::new(full).wrapping());
        }
        let cell = Cell::new(character).styled(span.style());
        if span.is_wide() {
            cells.push(cell.of_kind(CellKind::Wide));
            let spacer = Cell::BLANK.styled(span.style());
            cells.push(spacer.of_kind(CellKind::WideSpacer));
        } else {
            cells.push(cell);
        }
    }
    let last = Row::new(cells);
    rows.push(if line.is_open() {
        last.wrapping()
    } else {
        last
    });
    rows
}

// How many rows `wrap` gives of a line at a width, with no row
// made: counted a span at a time, so a long line of plain text is
// one division.
#[must_use]
pub fn rows_at(line: &Line, width: u16) -> usize {
    let width = usize::from(width.max(LEAST_WIDTH));
    let mut rows: usize = 1;
    let mut column: usize = 0;
    for span in line.spans() {
        let (more, at) = if span.is_wide() {
            after_wide(span.characters(), column, width)
        } else {
            after_ordinary(span.characters(), column, width)
        };
        rows += more;
        column = at;
    }
    rows
}

// How many rows more a span of ordinary characters takes from a
// column of a row, and the column after its last. A row that is
// full is left only when one more character comes.
const fn after_ordinary(characters: usize, column: usize, width: usize) -> (usize, usize) {
    if characters == 0 {
        return (0, column);
    }
    let last = column + characters - 1;
    (last / width, last % width + 1)
}

// The same for wide characters: a row holds half its width of them,
// and where one cell is left in a row, that cell is the spacer's.
const fn after_wide(characters: usize, column: usize, width: usize) -> (usize, usize) {
    let fit = (width - column) / WIDE_CELLS;
    if characters <= fit {
        return (0, column + characters * WIDE_CELLS);
    }
    let a_row = width / WIDE_CELLS;
    let rest = characters - fit;
    (rest.div_ceil(a_row), ((rest - 1) % a_row + 1) * WIDE_CELLS)
}
