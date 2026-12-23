use flux_cells::{Cursor, Row};
use flux_math::GridSize;

use crate::modes::Modes;

// What a pane shows of its shell at one moment, as plain values: a
// view is handed this and never the shell. The rows are the pane's
// rows in view, top to bottom, and not all of them need be the
// screen's own: where the screen has room, the first are lines kept
// from above it. The size is the screen's, which a row may fall
// short of where a program wrote no further. The cursor is where it
// is drawn, its row counted from the frame's top, where there is
// one: what shows words of Flux's own in a pane (why no shell could
// be started) has none.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PaneFrame {
    size: GridSize,
    rows: Vec<Row>,
    cursor: Option<Cursor>,
}

impl PaneFrame {
    // With no cursor: a frame of a screen says where its cursor is
    // after (`with_cursor`).
    #[must_use]
    pub const fn new(size: GridSize, rows: Vec<Row>) -> Self {
        Self {
            size,
            rows,
            cursor: None,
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
}

// What one ask of a shell gives back. It is one value, and not a
// frame alone, because what happened in the shell since the last ask
// will come with the frame: both are read under one hold of the
// shell's lock, so a frame never shows a command's rows before its
// start is known. There is no frame where the screen shows what the
// last frame given did, so a shell with nothing new copies nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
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
