use flux_cells::{Cursor, CursorShape};
use flux_color::Color;
use flux_drawlist::{Fill, FillKind};
use flux_font::CellSize;
use flux_math::GridSize;

use crate::constants::{CURSOR_BORDER, CURSOR_LINE_LEAST, CURSOR_LINE_PER_CELL};

// A pane's cursor as it is drawn: the cell it is on, and which part
// of that cell is colored. It is a place and no cell of a row's: it
// stands past a line's last character and on an empty row, where a
// row holds nothing for it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct DrawnCursor {
    pub(crate) column: u16,
    pub(crate) row: u16,
    pub(crate) kind: FillKind,
}

// What a pane's cursor is drawn from, besides the cursor: how many
// columns and rows of its frame are drawn (`PaneFrame::drawn`: a
// row more than the screen has, for a view between two rows) and
// their cell, the settings' shape, and whether a key typed now
// goes to this pane of a window that has the keyboard.
#[derive(Clone, Copy, Debug)]
pub(crate) struct DrawnIn {
    pub(crate) drawn: GridSize,
    pub(crate) cell: CellSize,
    pub(crate) settings: CursorShape,
    pub(crate) typed_at: bool,
}

impl DrawnCursor {
    // None where the frame has no cursor, where its program hid it,
    // and where it is on no cell that is drawn.
    //
    // Where it is typed at, it is the shape its program asked for,
    // and the settings' where the program asked for none. Anywhere
    // else it is a cell's border, whatever shape was asked for:
    // where a cursor is, and that typing does not go there. The old
    // Flux drew the settings' shape whatever a program asked, and
    // no cursor at all in a pane without the focus.
    pub(crate) fn of(cursor: Option<Cursor>, pane: DrawnIn) -> Option<Self> {
        let cursor = cursor.filter(|cursor| {
            cursor.shown() && cursor.column() < pane.drawn.columns && cursor.row() < pane.drawn.rows
        })?;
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
            column: cursor.column(),
            row: cursor.row(),
            kind,
        })
    }

    // A block is under its character, which is drawn in the color
    // that shows on it. A line changes no character's color, and is
    // over it: under a letter's tail it would be cut, and under a
    // full block, which leaves none of its cell clear, not seen.
    pub(crate) const fn fill(self, color: Color) -> Fill {
        let fill = Fill::new(self.row, self.column..self.column + 1, color).of_kind(self.kind);
        if self.is_a_block() {
            fill
        } else {
            fill.over_text()
        }
    }

    const fn is_a_block(self) -> bool {
        matches!(self.kind, FillKind::Whole)
    }

    // Whether the cell at `column` of `row` is under it whole: only
    // a block covers its character.
    pub(crate) const fn covers(self, column: u16, row: u16) -> bool {
        self.is_a_block() && self.column == column && self.row == row
    }
}
