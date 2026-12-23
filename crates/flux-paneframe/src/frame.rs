use flux_cells::Row;
use flux_math::GridSize;

use crate::modes::Modes;

// What a pane shows of its shell at one moment, as plain values: a
// view is handed this and never the shell. The rows are the screen's
// that are in view, top to bottom, and the size is the screen's own,
// which a row may fall short of where a program wrote no further.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PaneFrame {
    size: GridSize,
    rows: Vec<Row>,
}

impl PaneFrame {
    #[must_use]
    pub const fn new(size: GridSize, rows: Vec<Row>) -> Self {
        Self { size, rows }
    }

    #[must_use]
    pub const fn size(&self) -> GridSize {
        self.size
    }

    #[must_use]
    pub fn rows(&self) -> &[Row] {
        &self.rows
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
