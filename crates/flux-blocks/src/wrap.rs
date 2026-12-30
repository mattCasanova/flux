use std::mem;

use flux_cells::{Cell, CellKind, Row};
use flux_math::GridSize;

use crate::line::{Line, Span};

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
// A cut wide character takes one cell and asks for room for two, as
// the library has it, but for one that was its row's last (`Takes`):
// so at the width it was written at, every cell is where it was.
//
// A line that has ended gives a last row as long as what is left of
// it, and one row of no cells where it is empty. An open line's
// last row says that it goes on, as its rest is still to come.
//
// A width under two cells is taken as two.
#[must_use]
pub fn wrap(line: &Line, width: u16) -> Vec<Row> {
    let width = usize::from(width.max(GridSize::LEAST_COLUMNS));
    rows_of(line, line.characters(), width, usize::MAX)
}

// Some of the rows `wrap` gives of a line: as many as `count` from
// its row `first`, the first being row nought. No row before them
// is made, and none after: a view shows a few rows of a line that
// may be a million characters, at every frame.
pub(crate) fn wrap_rows(line: &Line, width: u16, first: usize, count: usize) -> Vec<Row> {
    let in_all = rows_at(line, width);
    if first >= in_all {
        return Vec::new();
    }
    let from = line.characters_from(start_of(line, width, first));
    let width = usize::from(width.max(GridSize::LEAST_COLUMNS));
    rows_of(line, from, width, count.min(in_all - first))
}

// As many rows as `most` of the characters given, which start a row
// of their line, and are the rest of it.
fn rows_of<C>(line: &Line, characters: C, width: usize, most: usize) -> Vec<Row>
where
    C: Iterator<Item = (char, Span)>,
{
    // An edge left blank for a wide character makes more rows than
    // this, and they are few.
    let mut rows = Vec::with_capacity(most.min(line.cells().div_ceil(width).max(1)));
    if most == 0 {
        return rows;
    }
    let mut cells = Vec::with_capacity(width.min(line.cells()));
    for (character, span) in characters {
        if cells.len() + span.room_each() > width {
            if cells.len() < width {
                cells.push(Cell::BLANK.of_kind(CellKind::EdgeSpacer));
            }
            let full = mem::replace(&mut cells, Vec::with_capacity(width));
            rows.push(Row::new(full).wrapping());
            if rows.len() == most {
                return rows;
            }
        }
        let cell = Cell::new(character).styled(span.style());
        if span.is_wide() {
            cells.push(cell.of_kind(CellKind::Wide));
            let spacer = Cell::BLANK.styled(span.style());
            cells.push(spacer.of_kind(CellKind::WideSpacer));
        } else if span.is_cut() {
            cells.push(cell.of_kind(CellKind::Wide));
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
    let width = usize::from(width.max(GridSize::LEAST_COLUMNS));
    let mut rows: usize = 1;
    let mut column: usize = 0;
    for span in line.spans() {
        let (more, at) = after(*span, column, width);
        rows += more;
        column = at;
    }
    rows
}

// Which of a line's rows at a width holds the cell `cells` into
// the line, the first row being row nought: the last row where the
// line is not that long. As `wrap` would say with no row made,
// counted a span at a time.
pub(crate) fn row_of(line: &Line, width: u16, cells: usize) -> usize {
    let width = usize::from(width.max(GridSize::LEAST_COLUMNS));
    let mut row: usize = 0;
    let mut column: usize = 0;
    let mut before: usize = 0;
    for span in line.spans() {
        let in_span = span.characters() * span.cells_each();
        if cells < before + in_span {
            let character = (cells - before) / span.cells_each();
            return row + rows_on(*span, character, column, width);
        }
        let (more, at) = after(*span, column, width);
        row += more;
        column = at;
        before += in_span;
    }
    row
}

// How many cells into its line a row of it at a width starts, the
// first row being row nought: all the line's cells for a row past
// its last. As `wrap` would say with no row made, counted a span
// at a time.
pub(crate) fn start_of(line: &Line, width: u16, row: usize) -> usize {
    let width = usize::from(width.max(GridSize::LEAST_COLUMNS));
    let mut at_row: usize = 0;
    let mut column: usize = 0;
    let mut before: usize = 0;
    for span in line.spans() {
        let (more, at) = after(*span, column, width);
        if row > at_row && row <= at_row + more {
            let first = first_on(*span, row - at_row, column, width);
            return before + first * span.cells_each();
        }
        at_row += more;
        column = at;
        before += span.characters() * span.cells_each();
    }
    if row == 0 { 0 } else { before }
}

// How many of a span's characters go in so many columns of a row.
// Where a wide one has one column left, that is the spacer's.
const fn fit(span: Span, columns: usize) -> usize {
    (columns + span.cells_each()).saturating_sub(span.room_each()) / span.cells_each()
}

// How many rows more a span takes from a column of a row, and the
// column after its last character. A row that is full is left only
// when one more character comes.
const fn after(span: Span, column: usize, width: usize) -> (usize, usize) {
    let here = fit(span, width - column);
    if span.characters() <= here {
        return (0, column + span.characters() * span.cells_each());
    }
    let a_row = fit(span, width);
    let rest = span.characters() - here;
    let in_the_last = (rest - 1) % a_row + 1;
    (rest.div_ceil(a_row), in_the_last * span.cells_each())
}

// How many rows on from the row a span starts in its character
// `index` is, the span's first being nought, where the span starts
// at `column` of its row.
const fn rows_on(span: Span, index: usize, column: usize, width: usize) -> usize {
    let here = fit(span, width - column);
    if index < here {
        0
    } else {
        1 + (index - here) / fit(span, width)
    }
}

// The other way: which of a span's characters is the first of the
// row `rows` on from the row the span starts in, for one row on or
// more that the span reaches.
const fn first_on(span: Span, rows: usize, column: usize, width: usize) -> usize {
    fit(span, width - column) + (rows - 1) * fit(span, width)
}

#[cfg(test)]
mod tests {
    use flux_cells::{Cell, CellKind, Row};

    use super::{row_of, start_of, wrap, wrap_rows};
    use crate::join::join;
    use crate::line::{Line, cells_in};

    // Runs of ordinary and of wide characters, of these lengths in
    // turn, as one line. The wide ones are whole, or cut.
    fn line_with(runs: &[usize], whole: bool) -> Line {
        let mut cells = Vec::new();
        for (index, characters) in runs.iter().enumerate() {
            for _ in 0..*characters {
                if index % 2 == 0 {
                    cells.push(Cell::new('x'));
                } else {
                    cells.push(Cell::new('\u{4e16}').of_kind(CellKind::Wide));
                    cells.extend(whole.then_some(Cell::BLANK.of_kind(CellKind::WideSpacer)));
                }
            }
        }
        join(None, &[Row::new(cells)])
            .pop()
            .expect("a row is a line")
    }

    fn line(runs: &[usize]) -> Line {
        line_with(runs, true)
    }

    fn lines() -> [Line; 7] {
        [
            line(&[]),
            line(&[7]),
            line(&[0, 5]),
            line(&[3, 2, 4, 3, 1]),
            line(&[1, 1, 1, 1, 6, 4]),
            line(&[12, 1, 12]),
            line_with(&[3, 2, 4, 3, 1], false),
        ]
    }

    // Some rows of a line are those rows of all of them, wherever
    // they start and however many are asked for, past its end too.
    #[test]
    fn some_rows_of_a_line_are_those_rows_of_the_whole_wrap() {
        for one in &lines() {
            for width in 2..=9 {
                let rows = wrap(one, width);
                for first in 0..rows.len() + 2 {
                    for count in 0..rows.len() + 2 {
                        let from = first.min(rows.len());
                        let to = (first + count).min(rows.len());
                        assert_eq!(
                            wrap_rows(one, width, first, count),
                            rows.get(from..to).unwrap_or_default(),
                            "width {width}, {count} from {first}"
                        );
                    }
                }
            }
        }
    }

    // What is counted is what `wrap` makes: every row's start, and
    // the row of every cell, at each width a wide character does
    // and does not fit a row's end at.
    #[test]
    fn a_rows_start_and_a_cells_row_are_counted_as_wrap_makes_them() {
        for one in &lines() {
            for width in 2..=9 {
                let rows = wrap(one, width);
                let mut start: usize = 0;
                for (index, row) in rows.iter().enumerate() {
                    assert_eq!(start_of(one, width, index), start, "width {width}");
                    for cell in start..start + cells_in(row) {
                        assert_eq!(row_of(one, width, cell), index, "width {width}");
                    }
                    start += cells_in(row);
                }
                assert_eq!(start, one.cells());
                assert_eq!(
                    row_of(one, width, start + 5),
                    rows.len() - 1,
                    "past its end"
                );
                assert_eq!(start_of(one, width, rows.len() + 5), start, "past its end");
            }
        }
    }
}
