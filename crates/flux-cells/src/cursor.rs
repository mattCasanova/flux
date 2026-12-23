// What a cursor is drawn as: a block over its whole cell, a line
// along the cell's foot, or a bar down its left edge. A program
// asks for one of the three.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CursorShape {
    Block,
    Underline,
    Bar,
}

// Where a screen's cursor is, and what its program has said of it.
// It is a place and not a cell's: it stands past the last character
// of a line and on a row nothing is written on, where a row holds
// no cell for it. The screen says it, a frame carries it beside its
// rows and the views draw it, as they do a row.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Cursor {
    column: u16,
    row: u16,
    shown: bool,
    asked: Option<CursorShape>,
}

impl Cursor {
    // Shown, and with no shape asked for, as a screen's cursor is
    // until its program says otherwise (`hidden`, `asking`). It is
    // made here and not field by field, so what a later step adds
    // (whether it blinks) changes no cursor already written.
    #[must_use]
    pub const fn at(column: u16, row: u16) -> Self {
        Self {
            column,
            row,
            shown: true,
            asked: None,
        }
    }

    #[must_use]
    pub const fn hidden(self) -> Self {
        Self {
            shown: false,
            ..self
        }
    }

    #[must_use]
    pub const fn asking(self, shape: CursorShape) -> Self {
        Self {
            asked: Some(shape),
            ..self
        }
    }

    // The cursor on another row, all else as it was: a frame that
    // shows rows above the screen's first has the cursor that many
    // rows lower than the screen says it.
    #[must_use]
    pub const fn on_row(self, row: u16) -> Self {
        Self { row, ..self }
    }

    #[must_use]
    pub const fn column(self) -> u16 {
        self.column
    }

    #[must_use]
    pub const fn row(self) -> u16 {
        self.row
    }

    // False where its program hid it (`CSI ? 25 l`). It still has
    // its place.
    #[must_use]
    pub const fn shown(self) -> bool {
        self.shown
    }

    // The shape its program asked for (`CSI n SP q`), or none where
    // it asked for none: whoever draws it then draws the settings'.
    #[must_use]
    pub const fn asked(self) -> Option<CursorShape> {
        self.asked
    }
}
