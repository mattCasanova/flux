use flux_cells::Row;

use crate::line::{Joined, Line};

// Rows that have left a screen's top, oldest first, joined into the
// lines they are rows of. A row that says its line goes on is
// joined with the row after it, so a row need not be as wide as the
// one before: the pieces of a line may come at two widths, where a
// screen changed width between them.
//
// `open` is the line the rows go on with: the last of the lines
// joined before, where that one is open. What is given back is that
// line and every line after it, and the last of them is open where
// the last row said its line goes on.
#[must_use]
pub fn join(open: Option<Line>, rows: &[Row]) -> Vec<Line> {
    joined(open, rows)
}

// `join`, of rows in whatever form a line takes them.
pub(crate) fn joined<R: Joined>(open: Option<Line>, rows: &[R]) -> Vec<Line> {
    let mut lines: Vec<Line> = open.into_iter().collect();
    for row in rows {
        match lines.last_mut() {
            Some(last) if last.is_open() => row.onto(last),
            _ => {
                let mut line = Line::begun();
                row.onto(&mut line);
                lines.push(line);
            }
        }
    }
    lines
}
