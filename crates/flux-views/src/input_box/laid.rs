use std::fmt::{self, Debug, Formatter};
use std::ops::Range;

use flux_cells::Row;

use super::CellsOf;
use super::beside::Painted;
use super::wrapped::Wrapped;
use crate::line_edit::LineEdit;

// As much of what a box holds as its rows show.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Laid {
    pub(super) rows: Vec<Row>,
    // Its column and its row. None where an input method has its own, or
    // shows none.
    pub(super) caret: Option<(u16, u16)>,
    // Top first.
    pub(super) composing: Vec<Composed>,
    // Whether its first row is the text's.
    pub(super) has_the_start: bool,
    // The columns selected on each of its rows that has any, top first.
    pub(super) selected: Vec<(usize, Range<u16>)>,
}

// A part of the text on a row in view, and which of the parts it is.
pub(super) struct OnARow {
    pub(super) row: u16,
    pub(super) columns: Range<u16>,
    pub(super) part: usize,
}

// The columns of text an input method is putting together, on one of the
// rows it is on, and those of the part it marks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Composed {
    pub(super) row: u16,
    pub(super) all: Range<u16>,
    pub(super) marked: Range<u16>,
}

impl Laid {
    pub(super) const fn empty() -> Self {
        Self {
            rows: Vec::new(),
            caret: Some((0, 0)),
            composing: Vec::new(),
            has_the_start: true,
            selected: Vec::new(),
        }
    }
}

// A box's text wrapped, with what is being composed at the caret, beside the
// very text, caret and columns it was made of: so it is known to be that of
// a box still, and is made again only where one of them is another.
#[derive(Clone)]
pub(super) struct Kept {
    of: LineEdit,
    columns: u16,
    pub(super) wrapped: Wrapped,
    // In bytes of what is shown.
    caret: usize,
    composing: Range<usize>,
    marked: Range<usize>,
    has_caret: bool,
    selected: Range<usize>,
}

// It is what a person typed.
impl Debug for Kept {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str("hidden")
    }
}

impl Kept {
    pub(super) fn of(line: &LineEdit, columns: u16, cells_of: CellsOf) -> Self {
        let (before, after) = (line.typed().before_caret(), line.typed().after_caret());
        let start = before.len();
        let made = |text: &str, marked: Range<usize>, end: usize, has_caret| Self {
            of: line.as_shown(),
            columns,
            wrapped: Wrapped::of(text, marked.end, columns, cells_of),
            caret: marked.end,
            composing: start..end,
            marked,
            has_caret,
            // Nothing is, while a text is being composed.
            selected: line.typed().selection().unwrap_or(end..end),
        };
        let Some(parts) = line.composing() else {
            return made(line.typed().text(), start..start, start, true);
        };
        let marked = start + parts.before.len();
        let caret = marked + parts.marked.len();
        let text = [before, &parts.before, &parts.marked, &parts.after, after].concat();
        made(&text, marked..caret, caret + parts.after.len(), parts.caret)
    }

    pub(super) fn is_of(&self, line: &LineEdit, columns: u16) -> bool {
        self.columns == columns && self.of.is_shown_as(line)
    }

    // The first of so many rows in view: the one with this byte in it, but
    // where the caret would be out of view, or there would be blank rows while
    // there is text for them.
    fn top(&self, byte: usize, count: usize) -> usize {
        let caret = self.wrapped.row_of(self.caret);
        let lowest = self.wrapped.rows.len().saturating_sub(count);
        let least = (caret + 1).saturating_sub(count);
        let top = self.wrapped.row_of(byte).max(least);
        top.min(caret).min(lowest)
    }

    // And the byte that row starts with.
    pub(super) fn top_byte(&self, byte: usize, count: usize) -> usize {
        self.wrapped.start_of(self.top(byte, count))
    }

    pub(super) fn laid(&self, top_byte: usize, count: usize) -> Laid {
        let top = self.top(top_byte, count);
        let in_view = top..self.wrapped.rows.len().min(top + count);
        let selected = in_view.clone().filter_map(|row| {
            let columns = self.columns_on(row, &self.selected)?;
            (!columns.is_empty()).then_some((row - top, columns))
        });
        let composing = in_view.clone().filter_map(|row| {
            let all = self.columns_on(row, &self.composing)?;
            Some(Composed {
                row: count_of(row - top),
                marked: self
                    .columns_on(row, &self.marked)
                    .unwrap_or(all.start..all.start),
                all,
            })
        });
        let caret = self
            .wrapped
            .place_of(self.caret)
            .filter(|_| self.has_caret)
            .map(|caret| (count_of(caret.column), count_of(caret.row - top)));
        Laid {
            composing: composing.collect(),
            caret,
            has_the_start: top == 0,
            selected: selected.collect(),
            rows: self
                .wrapped
                .rows
                .get(in_view)
                .map_or_default(<[Row]>::to_vec),
        }
    }

    // The column and the row of a byte of the text before the caret, of so many
    // rows in view. Of one over those, the first there is.
    pub(super) fn place_in_view(&self, at: usize, top_byte: usize, count: usize) -> (u16, u16) {
        let top = self.top(top_byte, count);
        let place = self.wrapped.place_of(at).filter(|place| place.row >= top);
        place.map_or((0, 0), |place| {
            (count_of(place.column), count_of(place.row - top))
        })
    }

    pub(super) fn painted(&self, parts: &[Painted], top_byte: usize, count: usize) -> Vec<OnARow> {
        let top = self.top(top_byte, count);
        let in_view = top..self.wrapped.rows.len().min(top + count);
        let on_a_row = |row: usize| {
            let places = self.wrapped.places_on(row);
            let first = places.first().map_or(0, |place| place.at);
            let last = places.last().map_or(0, |place| place.at);
            let is_on_it = move |at: &Range<usize>| at.start <= last && first < at.end;
            let its = parts.iter().enumerate();
            its.filter(move |(_, part)| is_on_it(&part.at))
                .filter_map(move |(part, painted)| {
                    Some(OnARow {
                        row: count_of(row - top),
                        columns: self.columns_on(row, &painted.at)?,
                        part,
                    })
                })
        };
        in_view.flat_map(on_a_row).collect()
    }

    // The byte of the text at a column of a row in view, of so many: the last
    // before it where that is in a character or past its line's end.
    pub(super) fn byte_at(
        &self,
        (column, row): (u16, u16),
        top_byte: usize,
        count: usize,
    ) -> usize {
        let last = self.wrapped.rows.len().saturating_sub(1);
        let row = (self.top(top_byte, count) + usize::from(row)).min(last);
        let place = self.wrapped.nearest(row, column.into());
        place.map_or(0, |place| place.at)
    }

    // Those that the characters of a range of what is shown take on a row.
    fn columns_on(&self, row: usize, range: &Range<usize>) -> Option<Range<u16>> {
        let mut on_it = self
            .wrapped
            .places_on(row)
            .iter()
            .filter(|place| range.contains(&place.at));
        let first = on_it.next()?;
        let last = on_it.next_back().unwrap_or(first);
        Some(count_of(first.column)..count_of(last.column + last.takes))
    }
}

// Never more than a pane's columns or rows.
fn count_of(cells: usize) -> u16 {
    u16::try_from(cells).unwrap_or(u16::MAX)
}
