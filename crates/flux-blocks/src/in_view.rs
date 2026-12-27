use std::ops::Range;

use flux_cells::Row;
use flux_math::RowPart;

use crate::blank::Blank;
use crate::place::Place;
use crate::selection::columns_taken;
use crate::strip::Strip;
use crate::stuck::Stuck;

// What a view of a column shows, from its top down.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct InView {
    pub(crate) rows: Vec<Row>,
    pub(crate) scrolled_off: RowPart,
    pub(crate) strips: Vec<Strip>,
    pub(crate) stuck: Option<Stuck>,
    // The first of the rows under the lines kept that is in view, and
    // which row of the view it is.
    pub(crate) under: Option<(usize, usize)>,
    pub(crate) blank: Option<Blank>,
    pub(crate) typed: Vec<Range<usize>>,
    // Where each row starts.
    pub(crate) starts: Vec<Place>,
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

    // The header that stays at the view's top, where its own strip is off it.
    #[must_use]
    pub const fn stuck(&self) -> Option<&Stuck> {
        self.stuck.as_ref()
    }

    #[must_use]
    pub fn starts(&self) -> &[Place] {
        &self.starts
    }

    // Which columns of which rows are among what is taken, a view being so
    // wide, top first. A line taken past its end is to the view's edge.
    #[must_use]
    pub fn taken(&self, range: &Range<Place>, width: u16) -> Vec<(usize, Range<u16>)> {
        let rows = self.starts.iter().copied().zip(&self.rows);
        columns_taken(rows, range, width)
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
