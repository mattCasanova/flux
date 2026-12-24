use std::ops::Range;

use flux_cells::{CursorShape, columns_of};
use flux_color::Color;
use flux_drawlist::{Fill, FillKind};
use flux_font::CellSize;
use flux_paneframe::PaneFrame;

use crate::constants::{CURSOR_BORDER, CURSOR_LINE_LEAST, CURSOR_LINE_PER_CELL};
use crate::wide::in_view;

// A pane's cursor as it is drawn: the cell it is on, both cells
// where that is either one of a wide character's, and which part of
// them is colored. It is a place and no cell of a row's: it stands
// past a line's last character and on an empty row, where a row
// holds nothing for it.
#[derive(Clone, Debug)]
pub(crate) struct DrawnCursor {
    pub(crate) columns: Range<u16>,
    row: u16,
    pub(crate) kind: FillKind,
}

// What a pane's cursor is drawn from, besides its frame: the size
// of a cell, the settings' shape, and whether a key typed now goes
// to this pane of a window that has the keyboard.
#[derive(Clone, Copy, Debug)]
pub(crate) struct DrawnIn {
    pub(crate) cell: CellSize,
    pub(crate) settings: CursorShape,
    pub(crate) typed_at: bool,
}

impl DrawnCursor {
    // None where the frame has no cursor, where its program hid it,
    // and where it is past the frame's columns.
    //
    // Where it is typed at, it is the shape its program asked for,
    // and the settings' where the program asked for none. Anywhere
    // else it is a cell's border, whatever shape was asked for:
    // where a cursor is, and that typing does not go there. The old
    // Flux drew the settings' shape whatever a program asked, and
    // no cursor at all in a pane without the focus.
    pub(crate) fn of(frame: &PaneFrame, pane: DrawnIn) -> Option<Self> {
        let columns = frame.size().columns;
        let cursor = frame
            .cursor()
            .filter(|cursor| cursor.shown() && cursor.column() < columns)?;
        let written = frame
            .rows()
            .get(usize::from(cursor.row()))
            .map_or_default(|row| in_view(row, columns));
        // How thick a line is, is a look, and so said here, in
        // points: it grows with the cell, and is the same on every
        // screen, where the old Flux's two pixels were half as
        // thick on a screen of two pixels to a point.
        let line = (pane.cell.height * CURSOR_LINE_PER_CELL).max(CURSOR_LINE_LEAST);
        let kind = if pane.typed_at {
            match cursor.asked().unwrap_or(pane.settings) {
                CursorShape::Block => FillKind::Whole,
                CursorShape::Underline => FillKind::Foot { thickness: line },
                CursorShape::Bar => FillKind::LeftEdge { thickness: line },
            }
        } else {
            FillKind::Border {
                thickness: CURSOR_BORDER,
            }
        };
        Some(Self {
            columns: columns_of(written, cursor.column()),
            row: cursor.row(),
            kind,
        })
    }

    // A block is under its character, which is drawn in the color
    // that shows on it. A line changes no character's color, and is
    // over it: under a letter's tail it would be cut, and under a
    // full block, which leaves none of its cell clear, not seen.
    // `row` is its own in the grid it is drawn in.
    pub(crate) const fn fill(self, row: u16, color: Color) -> Fill {
        let is_a_block = self.is_a_block();
        let fill = Fill::new(row, self.columns, color).of_kind(self.kind);
        if is_a_block { fill } else { fill.over_text() }
    }

    const fn is_a_block(&self) -> bool {
        matches!(self.kind, FillKind::Whole)
    }

    // Which of some rows side by side of the frame it is on, the first
    // of them being row nought.
    pub(crate) fn row_in(&self, rows: Range<usize>) -> Option<u16> {
        let its = usize::from(self.row);
        (0..)
            .zip(rows)
            .find_map(|(row, index)| (index == its).then_some(row))
    }

    // Whether the cell at `column` of its row is under it whole: only
    // a block covers its character.
    pub(crate) fn covers(&self, column: u16) -> bool {
        self.is_a_block() && self.columns.contains(&column)
    }
}
