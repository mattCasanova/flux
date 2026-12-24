use flux_cells::Row;
use flux_math::{RowPart, RowsUp};

use crate::line::{Line, cells_in};
use crate::place::Place;
use crate::scrollback::Scrollback;
use crate::view_top::ViewTop;
use crate::wrap::{row_of, rows_at, start_of, wrap};

// All there is to scroll through, as one column of rows at a
// width, top first: every line kept, under the floor or not,
// wrapped at that width, and under them the rows that have not
// left the screen yet, as they are. A view scrolled off its rest
// asks this for its rows, and moves through it.
//
// A row of it is named by the `Place` it starts at. The rows under
// the lines kept have places too: each is a row of the line it
// will be kept as, so a place in them is the same place once they
// are kept, for as long as they leave the screen by its top as
// they are. (A program that inserts or deletes lines, scrolls a
// region or erases changes which line a row under them is: a view
// is then a few rows off, which nobody scrolling minds. Whatever
// must stay on its text, a selection, will mind.)
//
// Nothing here counts every line, and a line is wrapped only to be
// shown: rows are asked for from a place, and only the lines they
// are rows of are wrapped; a place's row is counted, and a place
// is moved by walking the lines it crosses, counted too.
#[derive(Debug)]
pub struct Column<'a> {
    kept: &'a Scrollback,
    under: &'a [Row],
    // Where each row of `under` starts.
    starts: Vec<Place>,
    width: u16,
}

// The rows of a column from a place: `rows`, and which of them
// each of the rows under the lines kept is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InView {
    rows: Vec<Row>,
    // How many of `rows` are of the lines kept: the rest are the
    // rows under them, from `under_from` on.
    kept: usize,
    under_from: usize,
}

impl InView {
    #[must_use]
    pub fn into_rows(self) -> Vec<Row> {
        self.rows
    }

    // Which of its rows the row `index` of the rows under the lines
    // kept is, where that one is in view: a cursor on that row is
    // drawn on this one.
    #[must_use]
    pub fn row_of_under(&self, index: usize) -> Option<usize> {
        let row = self.kept + index.checked_sub(self.under_from)?;
        (row < self.rows.len()).then_some(row)
    }
}

// A row of the column as it is found: a row of a line kept, by the
// line's place among the lines and the row's among its rows at the
// column's width, or one of the rows under them. They are in the
// column's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Spot {
    Kept { line: usize, row: usize },
    Under(usize),
}

impl<'a> Column<'a> {
    pub(crate) fn new(kept: &'a Scrollback, under: &'a [Row], width: u16) -> Self {
        let mut at = kept.foot_of_kept();
        let starts = under
            .iter()
            .map(|row| {
                let start = at;
                at = if row.wraps() {
                    at.further(cells_in(row))
                } else {
                    at.next_line()
                };
                start
            })
            .collect();
        Self {
            kept,
            under,
            starts,
            width,
        }
    }

    // The first of the column's last `rows` rows, and its first
    // row where it has fewer: where a view of that many rows has
    // its top with its foot at the column's foot.
    #[must_use]
    pub fn top_of_last(&self, rows: usize) -> Place {
        let Some(last) = self.last() else {
            return self.kept.foot_of_kept();
        };
        let first = self
            .up(last, rows.saturating_sub(1))
            .unwrap_or_else(|| self.first());
        self.place(first)
    }

    // The rows from a place down, `most` of them at most: from the
    // row the place is in. A place whose line has gone is the
    // oldest row there is.
    #[must_use]
    pub fn rows_from(&self, place: Place, most: usize) -> InView {
        self.rows_from_by(place, most, wrap)
    }

    fn rows_from_by<W>(&self, place: Place, most: usize, mut wrapped: W) -> InView
    where
        W: FnMut(&Line, u16) -> Vec<Row>,
    {
        let mut rows = Vec::new();
        let under_from = match self.spot(place) {
            None => self.under.len(),
            Some(Spot::Under(index)) => index,
            Some(Spot::Kept { line, row }) => {
                let mut above = row;
                for kept in self.kept.lines.iter().skip(line) {
                    if rows.len() >= most {
                        break;
                    }
                    let left = most - rows.len();
                    let of_line = wrapped(kept, self.width);
                    rows.extend(of_line.into_iter().skip(above).take(left));
                    above = 0;
                }
                0
            }
        };
        let kept = rows.len();
        let left = most.saturating_sub(kept);
        rows.extend(self.under.iter().skip(under_from).take(left).cloned());
        InView {
            rows,
            kept,
            under_from,
        }
    }

    // A view's top moved by some rows: up, toward the oldest line,
    // where `by` is more than none. It stops at the column's first
    // row, with none of that row off the top, and at its last.
    // None where that is the row and the part it was at.
    #[must_use]
    pub fn moved(&self, from: ViewTop, by: RowsUp) -> Option<ViewTop> {
        let spot = self.spot(from.place())?;
        let (down, part) = by.applied_to(from.part());
        let (to, part) = match usize::try_from(down) {
            Ok(rows) => (self.down(spot, rows), part),
            Err(_) => self
                .up(spot, down.unsigned_abs())
                .map_or_else(|| (self.first(), RowPart::NONE), |to| (to, part)),
        };
        (to != spot || part != from.part()).then(|| ViewTop::new(self.place(to), part))
    }

    // Whether a place's row is above another's. Two places in one
    // row are neither above the other.
    #[must_use]
    pub fn is_above(&self, place: Place, other: Place) -> bool {
        self.spot(place) < self.spot(other)
    }

    // The row a place is in: the last row that starts at or before
    // it, and the first row where none does, which is where a
    // place in a line that has gone comes to. None where the
    // column has no row. The row of a line kept is counted, and the
    // line is not wrapped.
    fn spot(&self, place: Place) -> Option<Spot> {
        if self.starts.first().is_some_and(|first| place >= *first) {
            let from_here_on = self.starts.partition_point(|start| *start <= place);
            return Some(Spot::Under(from_here_on.saturating_sub(1)));
        }
        let Some(last) = self.kept.lines.len().checked_sub(1) else {
            return (!self.under.is_empty()).then_some(Spot::Under(0));
        };
        // A line that has gone is under none: the oldest there is.
        let index = place.line.saturating_sub(self.kept.gone);
        let line = index.min(last);
        let kept = self.kept.lines.get(line)?;
        let row = if place.line < self.kept.gone {
            0
        } else if index > last {
            // A place past the last line kept, with no row under
            // the lines to be in: the last row there is.
            rows_at(kept, self.width).saturating_sub(1)
        } else {
            row_of(kept, self.width, place.cells)
        };
        Some(Spot::Kept { line, row })
    }

    // Where a row starts. A row of a line kept is counted to, and
    // the line is not wrapped.
    fn place(&self, spot: Spot) -> Place {
        let start = match spot {
            Spot::Under(index) => self.starts.get(index).copied(),
            Spot::Kept { line, row } => self
                .kept
                .lines
                .get(line)
                .map(|kept| Place::new(self.kept.gone + line, start_of(kept, self.width, row))),
        };
        start.unwrap_or_else(|| {
            log::error!("{spot:?} is no row of its column: it is taken as the column's end");
            self.kept.foot_of_kept()
        })
    }

    // The column's first row: the oldest line's, or the first of
    // the rows under where no line is kept.
    fn first(&self) -> Spot {
        if self.kept.lines.is_empty() {
            Spot::Under(0)
        } else {
            Spot::Kept { line: 0, row: 0 }
        }
    }

    fn last(&self) -> Option<Spot> {
        if let Some(last) = self.under.len().checked_sub(1) {
            return Some(Spot::Under(last));
        }
        let line = self.kept.lines.len().checked_sub(1)?;
        let rows = rows_at(self.kept.lines.back()?, self.width);
        Some(Spot::Kept {
            line,
            row: rows.saturating_sub(1),
        })
    }

    // The row `rows` above a row. None where the column has not
    // that many above it. The lines crossed are counted, and none
    // is wrapped.
    fn up(&self, from: Spot, rows: usize) -> Option<Spot> {
        let (lines_above, mut left) = match from {
            Spot::Under(index) if rows <= index => return Some(Spot::Under(index - rows)),
            Spot::Under(index) => (self.kept.lines.len(), rows - index),
            Spot::Kept { line, row } if rows <= row => {
                return Some(Spot::Kept {
                    line,
                    row: row - rows,
                });
            }
            Spot::Kept { line, row } => (line, rows - row),
        };
        for (line, kept) in self.kept.lines.iter().enumerate().take(lines_above).rev() {
            let all = rows_at(kept, self.width);
            if left <= all {
                return Some(Spot::Kept {
                    line,
                    row: all - left,
                });
            }
            left -= all;
        }
        None
    }

    // The row `rows` under a row, and the column's last row where
    // it has not that many under it.
    fn down(&self, from: Spot, rows: usize) -> Spot {
        let mut left = rows;
        let under = match from {
            Spot::Under(index) => index,
            Spot::Kept { line, row } => {
                let mut row_of_it = row;
                for (index, kept) in self.kept.lines.iter().enumerate().skip(line) {
                    let under_it = rows_at(kept, self.width).saturating_sub(row_of_it);
                    if left < under_it {
                        return Spot::Kept {
                            line: index,
                            row: row_of_it + left,
                        };
                    }
                    left -= under_it;
                    row_of_it = 0;
                }
                0
            }
        };
        let to = Spot::Under(under.saturating_add(left));
        self.last().map_or(from, |last| to.min(last))
    }
}

#[cfg(test)]
mod tests {
    use flux_cells::Row;
    use flux_math::RowsUp;

    use crate::scrollback::Scrollback;
    use crate::view_top::ViewTop;
    use crate::wrap::wrap;

    fn numbered(lines: usize) -> Scrollback {
        let mut kept = Scrollback::new(lines);
        let rows: Vec<Row> = (0..lines)
            .map(|number| Row::from(format!("line {number}").as_str()))
            .collect();
        kept.keep(&rows);
        kept
    }

    // A pane may hold a hundred thousand lines, and a frame is asked
    // for at every change, wherever its view is scrolled to.
    #[test]
    fn the_rows_from_a_place_wrap_only_the_lines_in_view_however_many_are_kept() {
        let kept = numbered(100_000);
        let column = kept.column(&[], 80);
        let half_way = column
            .moved(ViewTop::at(column.top_of_last(1)), RowsUp::new(50_000.0))
            .expect("there are that many rows above the last");
        let mut wrapped: usize = 0;
        let view = column.rows_from_by(half_way.place(), 3, |line, width| {
            wrapped += 1;
            wrap(line, width)
        });
        assert_eq!(wrapped, 3);
        assert_eq!(
            view.rows,
            [
                Row::from("line 49999"),
                Row::from("line 50000"),
                Row::from("line 50001")
            ]
        );
    }

    // A place's row is counted and not made, so a line is wrapped
    // only to be shown: once, whichever of its rows the view starts
    // at.
    #[test]
    fn a_view_wraps_no_line_to_find_its_place_and_one_line_once_to_show_it() {
        let mut kept = Scrollback::new(10);
        let long = "0123456789".repeat(40);
        kept.keep(&[Row::from(long.as_str()), Row::from("after")]);
        let column = kept.column(&[], 10);
        let after = column.top_of_last(1);
        let in_the_long_line = column
            .moved(ViewTop::at(after), RowsUp::new(17.5))
            .expect("the long line is forty rows");
        assert!(column.is_above(in_the_long_line.place(), after));
        let mut wrapped: usize = 0;
        let mut counting = |line: &crate::line::Line, width| {
            wrapped += 1;
            wrap(line, width)
        };
        let nothing = column.rows_from_by(in_the_long_line.place(), 0, &mut counting);
        assert_eq!(nothing.rows, []);
        let two = column.rows_from_by(in_the_long_line.place(), 2, &mut counting);
        assert_eq!(wrapped, 1, "none for a view of no rows, and one for two");
        assert_eq!(
            two.rows,
            [
                Row::from("0123456789").wrapping(),
                Row::from("0123456789").wrapping()
            ]
        );
    }
}
