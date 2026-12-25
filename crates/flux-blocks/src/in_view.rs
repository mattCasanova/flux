use std::ops::Range;

use flux_cells::Row;
use flux_math::RowPart;

use crate::blank::Blank;
use crate::strip::Strip;

// What a view of a column shows, from its top down.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct InView {
    pub(crate) rows: Vec<Row>,
    pub(crate) scrolled_off: RowPart,
    pub(crate) strips: Vec<Strip>,
    // The first of the rows under the lines kept that is in view, and
    // which row of the view it is.
    pub(crate) under: Option<(usize, usize)>,
    pub(crate) blank: Option<Blank>,
    pub(crate) typed: Vec<Range<usize>>,
}

impl InView {
    #[must_use]
    pub const fn blank(&self) -> Option<Blank> {
        self.blank
    }

    // Those of its rows that are a prompt's, top first: the line typed there.
    #[must_use]
    pub fn typed(&self) -> &[Range<usize>] {
        &self.typed
    }

    pub(crate) fn rows_are_typed(&mut self, rows: Range<usize>) {
        match self.typed.last_mut() {
            _ if rows.is_empty() => {}
            Some(last) if last.end == rows.start => last.end = rows.end,
            _ => self.typed.push(rows),
        }
    }

    // Its rows, how much of the first is off the view's top, and its
    // strips. Where a strip is the first thing in view none of the
    // first row is off, and the strip says how much of itself is.
    #[must_use]
    pub fn into_parts(self) -> (Vec<Row>, RowPart, Vec<Strip>) {
        (self.rows, self.scrolled_off, self.strips)
    }

    // Which of its rows the row `index` of the rows under the lines
    // kept is, where that one is in view: a cursor on that row is
    // drawn on this one.
    #[must_use]
    pub fn row_of_under(&self, index: usize) -> Option<usize> {
        let (first, row) = self.under?;
        let row = row + index.checked_sub(first)?;
        (row < self.rows.len()).then_some(row)
    }
}
