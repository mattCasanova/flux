use flux_cells::{Cursor, Row};
use flux_math::{GridSize, RowPart};

use crate::modes::Modes;

// What a pane shows of its shell at one moment, as plain values: a
// view is handed this and never the shell. The rows are the pane's
// rows in view, top to bottom, and not all of them need be the
// screen's own: where the screen has room, the first are lines kept
// from above it, and a view scrolled back is lines kept and as much
// of the screen as is still in view. The size is the screen's,
// which a row may fall short of where a program wrote no further.
//
// A view scrolled between two rows has a part of its first row off
// its top (`scrolled_off`), and then holds one row more than the
// screen has, the last of them in view by that same part.
//
// The cursor is where it is drawn, its row counted from the
// frame's top, where there is one: what shows words of Flux's own
// in a pane (why no shell could be started) has none, and nor has a
// view scrolled to where the cursor's row is not.
#[derive(Clone, Debug, PartialEq)]
pub struct PaneFrame {
    size: GridSize,
    rows: Vec<Row>,
    cursor: Option<Cursor>,
    scrolled_off: RowPart,
}

impl PaneFrame {
    // With no cursor, and none of its first row scrolled off: a
    // frame of a screen says where its cursor is after
    // (`with_cursor`).
    #[must_use]
    pub const fn new(size: GridSize, rows: Vec<Row>) -> Self {
        Self {
            size,
            rows,
            cursor: None,
            scrolled_off: RowPart::NONE,
        }
    }

    #[must_use]
    pub fn with_cursor(self, cursor: Cursor) -> Self {
        Self {
            cursor: Some(cursor),
            ..self
        }
    }

    #[must_use]
    pub fn with_scrolled_off(self, part: RowPart) -> Self {
        Self {
            scrolled_off: part,
            ..self
        }
    }

    #[must_use]
    pub const fn size(&self) -> GridSize {
        self.size
    }

    #[must_use]
    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    #[must_use]
    pub const fn cursor(&self) -> Option<Cursor> {
        self.cursor
    }

    // How much of its first row is off the top of the pane.
    #[must_use]
    pub const fn scrolled_off(&self) -> RowPart {
        self.scrolled_off
    }

    // What is drawn of it: its screen's columns, and its screen's
    // rows or one more (`rows_drawn`).
    #[must_use]
    pub const fn drawn(&self) -> GridSize {
        GridSize {
            columns: self.size.columns,
            rows: Self::rows_drawn(self.size.rows, self.scrolled_off),
        }
    }

    // How many rows are drawn of a screen of `rows` with
    // `scrolled_off` of the first row off the pane's top: the
    // screen's own, and one more where a part of the first is off,
    // as that much of the row after the last is then in view. The
    // one place that says so: whoever makes a frame holds that many
    // rows, and whoever draws one draws that many.
    #[must_use]
    pub const fn rows_drawn(rows: u16, scrolled_off: RowPart) -> u16 {
        if scrolled_off.is_none() {
            rows
        } else {
            rows.saturating_add(1)
        }
    }
}

// What one ask of a shell gives back. It is one value, and not a
// frame alone, because what happened in the shell since the last ask
// will come with the frame: both are read under one hold of the
// shell's lock, so a frame never shows a command's rows before its
// start is known. There is no frame where the screen shows what the
// last frame given did, so a shell with nothing new copies nothing.
#[derive(Clone, Debug, PartialEq)]
pub struct Latest {
    pub frame: Option<PaneFrame>,
    // Whether the shell has ended: true at the take after its end
    // and at every take after that one. Its last frame stands.
    pub ended: bool,
    // What its program has asked for, as it stands at this take:
    // said at every take, with a frame or with none, as a program
    // can ask for a thing and draw nothing.
    pub modes: Modes,
}
