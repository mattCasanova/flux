use std::mem;

use flux_cells::{Cell, CellKind, Row, is_whole};
use flux_math::GridSize;

use super::CellsOf;
use crate::constants::{CELLS_ASKED_AT_ONCE, TAB_STOP};

// A text as rows of so many columns, each line of it wrapped as the
// terminal's column has it once zsh has drawn it there: a wide character that
// would be cut starts the next row, and a tab is blanks up to its stop, or to
// the row's end where that is no further.
#[derive(Clone)]
pub(super) struct Wrapped {
    // One says it wraps where its line goes on in the next.
    pub(super) rows: Vec<Row>,
    // Of each character, a line's end too, and last of the text's end.
    places: Vec<Place>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Place {
    // In bytes.
    pub(super) at: usize,
    pub(super) row: usize,
    pub(super) column: usize,
    // How many columns it takes.
    pub(super) takes: usize,
}

struct Wrapping {
    wide: usize,
    caret: usize,
    row: Vec<Cell>,
    wrapped: Wrapped,
}

impl Wrapped {
    // With the caret before a byte of the text. Where that is past a full row
    // it has the first column of the next, and there is a row for it.
    pub(super) fn of(text: &str, caret: usize, columns: u16, cells_of: CellsOf) -> Self {
        let wide = usize::from(columns.max(GridSize::LEAST_COLUMNS));
        let cells = cells_of_all(text, cells_of);
        let mut left = cells.as_slice();
        let mut wrapping = Wrapping {
            wide,
            caret,
            row: Vec::new(),
            wrapped: Self {
                rows: Vec::new(),
                places: Vec::with_capacity(text.len() + 1),
            },
        };
        for (at, character) in text.char_indices() {
            match character {
                '\n' => wrapping.ends_a_line(at),
                '\t' => wrapping.tab(at),
                _ => {
                    let (own, rest) = left.split_at(cells_taken(left, character));
                    wrapping.character(at, own);
                    left = rest;
                }
            }
        }
        wrapping.stands(text.len(), 0);
        wrapping.next_row(false);
        wrapping.wrapped
    }

    pub(super) fn places_on(&self, row: usize) -> &[Place] {
        let start = self.places.partition_point(|place| place.row < row);
        let end = self.places.partition_point(|place| place.row <= row);
        self.places.get(start..end).unwrap_or_default()
    }

    // The row with a byte in it, and the last for one past the text's end.
    pub(super) fn row_of(&self, at: usize) -> usize {
        let after = self.places.partition_point(|place| place.at <= at);
        let place = after.checked_sub(1).and_then(|nth| self.places.get(nth));
        place.map_or(0, |place| place.row)
    }

    pub(super) fn start_of(&self, row: usize) -> usize {
        self.places_on(row).first().map_or(0, |place| place.at)
    }

    pub(super) fn place_of(&self, at: usize) -> Option<Place> {
        let nth = self.places.binary_search_by_key(&at, |place| place.at);
        self.places.get(nth.ok()?).copied()
    }

    // The place on a row that is at a column, or the last before it. None
    // where there is no such row.
    pub(super) fn nearest(&self, row: usize, column: usize) -> Option<Place> {
        let on_it = self.places_on(row);
        let past = on_it.partition_point(|place| place.column <= column);
        on_it.get(past.checked_sub(1)?).copied()
    }
}

impl Wrapping {
    fn next_row(&mut self, wraps: bool) {
        let row = Row::new(mem::take(&mut self.row));
        self.wrapped
            .rows
            .push(if wraps { row.wrapping() } else { row });
    }

    // What begins at a byte of the text, and how much of the row that takes.
    fn stands(&mut self, at: usize, takes: usize) {
        let is_full = self.row.len() >= self.wide;
        if is_full && (takes > 0 || at == self.caret) {
            self.next_row(true);
        }
        self.wrapped.places.push(Place {
            at,
            row: self.wrapped.rows.len(),
            column: self.row.len(),
            takes,
        });
    }

    fn ends_a_line(&mut self, at: usize) {
        self.stands(at, 0);
        self.next_row(false);
    }

    fn tab(&mut self, at: usize) {
        let from = self.row.len() % self.wide;
        let stop = (from / TAB_STOP + 1) * TAB_STOP;
        let takes = stop.min(self.wide) - from;
        self.stands(at, takes);
        self.row.resize(self.row.len() + takes, Cell::BLANK);
    }

    fn character(&mut self, at: usize, cells: &[Cell]) {
        let left = self.wide.saturating_sub(self.row.len());
        if left > 0 && cells.len() > left {
            let edge = Cell::BLANK.of_kind(CellKind::EdgeSpacer);
            self.row.resize(self.wide, edge);
        }
        self.stands(at, cells.len());
        self.row.extend_from_slice(cells);
    }
}

// How many of the cells left are a character's: none for one that combines
// with the one before it, which a terminal has in that one's.
fn cells_taken(left: &[Cell], character: char) -> usize {
    match left.first() {
        Some(first) if first.character() == character => 1 + usize::from(is_whole(left)),
        _ => 0,
    }
}

// Those of its characters one after another, but for its line ends and tabs,
// which are no character's.
fn cells_of_all(text: &str, cells_of: CellsOf) -> Vec<Cell> {
    let mut cells = Vec::with_capacity(text.len());
    let mut characters = text.chars().filter(|one| !matches!(one, '\n' | '\t'));
    loop {
        let some: String = characters.by_ref().take(CELLS_ASKED_AT_ONCE).collect();
        if some.is_empty() {
            return cells;
        }
        cells.extend(cells_of(&some));
    }
}
